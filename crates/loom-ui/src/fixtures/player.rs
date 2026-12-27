use crate::PlaybackControl;
use loom_audio::{Command, EngineError, OutputError};
use loom_domain::{OutputConnection, OutputDevice, OutputDeviceId, OutputDevices, OutputKind};
use std::sync::{Mutex, PoisonError};

#[derive(Default)]
pub struct FakePlayer {
    commands: Mutex<Vec<Command>>,
}

impl FakePlayer {
    pub fn commands(&self) -> Vec<Command> {
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub const OUTPUT_DEVICES: [(&str, &str, OutputKind, OutputConnection); 2] = [
    (
        "fake:speakers",
        "Desk speakers",
        OutputKind::Speakers,
        OutputConnection::Usb,
    ),
    (
        "fake:headphones",
        "Studio headphones",
        OutputKind::Headphones,
        OutputConnection::Bluetooth,
    ),
];

#[must_use]
pub fn output_device(index: usize) -> Option<OutputDevice> {
    let (id, name, kind, connection) = OUTPUT_DEVICES.get(index)?;
    Some(OutputDevice {
        id: OutputDeviceId::try_from(*id).ok()?,
        name: (*name).to_owned(),
        kind: *kind,
        connection: *connection,
    })
}

impl PlaybackControl for FakePlayer {
    fn send(&self, command: Command) -> Result<(), EngineError> {
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command);
        Ok(())
    }

    fn output_devices(&self) -> Result<OutputDevices, OutputError> {
        Ok(OutputDevices {
            devices: (0..OUTPUT_DEVICES.len())
                .filter_map(output_device)
                .collect(),
            default: output_device(0).map(|device| device.id),
        })
    }
}
