use std::{
    num::{NonZeroU16, NonZeroU32},
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
};

use cpal::{
    Device, DeviceId, DeviceType, FromSample, Host, I24, InterfaceType, OutputCallbackInfo,
    SampleFormat, SizedSample, Stream, SupportedStreamConfig, U24,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use loom_domain::{
    OutputConnection, OutputDevice, OutputDeviceId, OutputDevices, OutputKind, OutputRoute,
};

use super::{AudioOutput, OutputError, SampleConsumer};
use crate::{AudioFormat, ChannelCount, SampleRate, native::output_route};

const STREAM_ERROR_CAPACITY: usize = 16;

pub struct DeviceOutput {
    device: Device,
    config: SupportedStreamConfig,
    format: AudioFormat,
    chosen: Option<OutputDeviceId>,
    stream: Option<Stream>,
    error_sender: SyncSender<OutputError>,
    errors: Receiver<OutputError>,
}

impl DeviceOutput {
    /// # Errors
    ///
    /// Returns [`OutputError`] when neither the chosen device nor the system
    /// default can be opened, or the device does not report a usable output
    /// configuration.
    #[tracing::instrument(skip_all)]
    pub fn open(choice: Option<&OutputDeviceId>) -> Result<Self, OutputError> {
        let host = cpal::default_host();
        let chosen = choice.and_then(|id| Some((id.clone(), chosen_device(&host, id)?)));
        let (chosen, device) = chosen.map_or((None, None), |(id, device)| (Some(id), Some(device)));
        let device = device
            .or_else(|| host.default_output_device())
            .ok_or(OutputError::NoDevice)?;
        let config = device
            .default_output_config()
            .map_err(|error| OutputError::Device(error.kind()))?;
        let format = AudioFormat {
            sample_rate: NonZeroU32::new(config.sample_rate())
                .map(SampleRate)
                .ok_or(OutputError::UnsupportedConfig)?,
            channels: NonZeroU16::new(config.channels())
                .map(ChannelCount)
                .ok_or(OutputError::UnsupportedConfig)?,
        };
        let (error_sender, errors) = mpsc::sync_channel(STREAM_ERROR_CAPACITY);
        tracing::info!(
            sample_rate = format.sample_rate.0.get(),
            channels = format.channels.0.get(),
            sample_format = %config.sample_format(),
            "audio output device opened"
        );
        Ok(Self {
            device,
            config,
            format,
            chosen,
            stream: None,
            error_sender,
            errors,
        })
    }

    pub fn stream_errors(&self) -> impl Iterator<Item = OutputError> + '_ {
        self.errors.try_iter()
    }

    fn build<T: SizedSample + FromSample<f32>>(
        &self,
        mut samples: SampleConsumer,
    ) -> Result<Stream, OutputError> {
        let error_sender = self.error_sender.clone();
        self.device
            .build_output_stream::<T, _, _>(
                self.config.config(),
                move |output: &mut [T], _: &OutputCallbackInfo| {
                    samples.fill(output);
                },
                move |error: cpal::Error| report(&error_sender, &error),
                None,
            )
            .map_err(|error| OutputError::Device(error.kind()))
    }
}

impl AudioOutput for DeviceOutput {
    fn format(&self) -> AudioFormat {
        self.format
    }

    #[tracing::instrument(skip_all)]
    fn start(&mut self, samples: SampleConsumer) -> Result<(), OutputError> {
        let stream = match self.config.sample_format() {
            SampleFormat::I8 => self.build::<i8>(samples),
            SampleFormat::I16 => self.build::<i16>(samples),
            SampleFormat::I24 => self.build::<I24>(samples),
            SampleFormat::I32 => self.build::<i32>(samples),
            SampleFormat::I64 => self.build::<i64>(samples),
            SampleFormat::U8 => self.build::<u8>(samples),
            SampleFormat::U16 => self.build::<u16>(samples),
            SampleFormat::U24 => self.build::<U24>(samples),
            SampleFormat::U32 => self.build::<u32>(samples),
            SampleFormat::U64 => self.build::<u64>(samples),
            SampleFormat::F32 => self.build::<f32>(samples),
            SampleFormat::F64 => self.build::<f64>(samples),
            _ => Err(OutputError::UnsupportedConfig),
        }?;
        stream
            .play()
            .map_err(|error| OutputError::Device(error.kind()))?;
        self.stream = Some(stream);
        Ok(())
    }

    fn stop(&mut self) {
        self.stream = None;
    }

    fn suspend(&mut self) -> Result<(), OutputError> {
        self.stream.as_ref().map_or(Ok(()), |stream| {
            stream
                .pause()
                .map_err(|error| OutputError::Device(error.kind()))
        })
    }

    fn resume(&mut self) -> Result<(), OutputError> {
        self.stream.as_ref().map_or(Ok(()), |stream| {
            stream
                .play()
                .map_err(|error| OutputError::Device(error.kind()))
        })
    }

    fn route(&self) -> OutputRoute {
        let host = cpal::default_host();
        let chosen = self
            .chosen
            .as_ref()
            .and_then(|id| Some((id.clone(), chosen_device(&host, id)?)));
        let (device, opened) = match chosen {
            Some((id, device)) => (Some(id), Some(device)),
            None => (None, host.default_output_device()),
        };
        let channels = opened
            .and_then(|device| device.default_output_config().ok())
            .map_or(0, |config| config.channels());
        let uid = device
            .as_ref()
            .and_then(|id| id.as_ref().parse::<DeviceId>().ok());
        OutputRoute {
            endpoint: output_route(uid.as_ref().map(DeviceId::id)),
            channels,
            device,
        }
    }
}

fn chosen_device(host: &Host, id: &OutputDeviceId) -> Option<Device> {
    let device = id
        .as_ref()
        .parse::<DeviceId>()
        .ok()
        .and_then(|parsed| host.device_by_id(&parsed));
    if device.is_none() {
        tracing::warn!("the chosen audio output is not available, using the system default");
    }
    device
}

/// # Errors
///
/// Returns [`OutputError`] when the system cannot list its audio outputs.
#[tracing::instrument(skip_all)]
pub fn output_devices() -> Result<OutputDevices, OutputError> {
    let host = cpal::default_host();
    let devices = host
        .output_devices()
        .map_err(|error| OutputError::Device(error.kind()))?
        .filter_map(|device| listed(&device))
        .collect();
    let default = host
        .default_output_device()
        .and_then(|device| output_id(&device));
    Ok(OutputDevices { devices, default })
}

fn output_id(device: &Device) -> Option<OutputDeviceId> {
    OutputDeviceId::try_from(device.id().ok()?.to_string()).ok()
}

fn listed(device: &Device) -> Option<OutputDevice> {
    let description = device.description().ok()?;
    Some(OutputDevice {
        id: output_id(device)?,
        name: description.name().to_owned(),
        kind: output_kind(description.device_type(), description.interface_type()),
        connection: output_connection(description.interface_type()),
    })
}

fn output_kind(device: DeviceType, interface: InterfaceType) -> OutputKind {
    match (device, interface) {
        (
            DeviceType::Headphones
            | DeviceType::Headset
            | DeviceType::Earpiece
            | DeviceType::HearingAid,
            _,
        ) => OutputKind::Headphones,
        (_, InterfaceType::Hdmi | InterfaceType::DisplayPort) => OutputKind::Display,
        (_, InterfaceType::BuiltIn) => OutputKind::Computer,
        _ => OutputKind::Speakers,
    }
}

fn output_connection(interface: InterfaceType) -> OutputConnection {
    match interface {
        InterfaceType::BuiltIn => OutputConnection::BuiltIn,
        InterfaceType::Usb => OutputConnection::Usb,
        InterfaceType::Bluetooth => OutputConnection::Bluetooth,
        InterfaceType::Hdmi => OutputConnection::Hdmi,
        InterfaceType::DisplayPort => OutputConnection::DisplayPort,
        InterfaceType::Spdif => OutputConnection::Digital,
        InterfaceType::Network => OutputConnection::Network,
        _ => OutputConnection::Other,
    }
}

fn report(sender: &SyncSender<OutputError>, error: &cpal::Error) {
    match sender.try_send(OutputError::Device(error.kind())) {
        Ok(()) | Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {}
    }
}

#[cfg(test)]
mod tests {
    use cpal::{DeviceType, InterfaceType};
    use loom_domain::{OutputConnection, OutputKind};

    use super::{output_connection, output_kind};

    #[test]
    fn headphones_are_headphones_whatever_their_connection() {
        assert_eq!(
            output_kind(DeviceType::Headset, InterfaceType::Usb),
            OutputKind::Headphones
        );
        assert_eq!(
            output_kind(DeviceType::Headphones, InterfaceType::Bluetooth),
            OutputKind::Headphones
        );
    }

    #[test]
    fn monitors_built_in_outputs_and_the_rest_get_their_own_kind() {
        assert_eq!(
            output_kind(DeviceType::Speaker, InterfaceType::Hdmi),
            OutputKind::Display
        );
        assert_eq!(
            output_kind(DeviceType::Speaker, InterfaceType::BuiltIn),
            OutputKind::Computer
        );
        assert_eq!(
            output_kind(DeviceType::Unknown, InterfaceType::Usb),
            OutputKind::Speakers
        );
    }

    #[test]
    fn connections_keep_the_interface_they_were_found_on() {
        assert_eq!(
            output_connection(InterfaceType::Bluetooth),
            OutputConnection::Bluetooth
        );
        assert_eq!(
            output_connection(InterfaceType::Spdif),
            OutputConnection::Digital
        );
        assert_eq!(
            output_connection(InterfaceType::Thunderbolt),
            OutputConnection::Other
        );
    }
}
