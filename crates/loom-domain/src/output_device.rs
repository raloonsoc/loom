use crate::OutputDeviceId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OutputKind {
    Computer,
    Headphones,
    Display,
    #[default]
    Speakers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OutputConnection {
    BuiltIn,
    Usb,
    Bluetooth,
    Hdmi,
    DisplayPort,
    Digital,
    Network,
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutputDevice {
    pub id: OutputDeviceId,
    pub name: String,
    pub kind: OutputKind,
    pub connection: OutputConnection,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutputDevices {
    pub devices: Vec<OutputDevice>,
    pub default: Option<OutputDeviceId>,
}

impl OutputDevices {
    #[must_use]
    pub fn playing(&self, chosen: Option<&OutputDeviceId>) -> Option<&OutputDevice> {
        let id = chosen.or(self.default.as_ref())?;
        self.devices.iter().find(|device| device.id == *id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IdError;

    fn device(id: &str) -> Result<OutputDevice, IdError> {
        Ok(OutputDevice {
            id: OutputDeviceId::try_from(id)?,
            name: id.to_owned(),
            kind: OutputKind::default(),
            connection: OutputConnection::default(),
        })
    }

    fn listed() -> Result<OutputDevices, IdError> {
        Ok(OutputDevices {
            devices: vec![device("speakers")?, device("headphones")?],
            default: Some(OutputDeviceId::try_from("speakers")?),
        })
    }

    #[test]
    fn plays_on_the_system_default_until_a_device_is_chosen() -> Result<(), IdError> {
        let listed = listed()?;

        assert_eq!(
            listed.playing(None).map(|device| device.name.as_str()),
            Some("speakers")
        );
        assert_eq!(
            listed
                .playing(Some(&OutputDeviceId::try_from("headphones")?))
                .map(|device| device.name.as_str()),
            Some("headphones")
        );
        Ok(())
    }

    #[test]
    fn a_chosen_device_that_is_gone_is_not_shown_as_playing() -> Result<(), IdError> {
        assert_eq!(
            listed()?.playing(Some(&OutputDeviceId::try_from("unplugged")?)),
            None
        );
        Ok(())
    }
}
