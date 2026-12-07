use crate::OutputDeviceId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutputDevice {
    pub id: OutputDeviceId,
    pub name: String,
}
