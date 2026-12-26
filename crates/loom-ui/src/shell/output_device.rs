use std::sync::Arc;

use loom_domain::OutputDeviceId;

use super::Shell;

impl Shell {
    pub fn remember_output_device(&mut self, device: Option<OutputDeviceId>) {
        self.output_device.clone_from(&device);
        let store = Arc::clone(&self.settings_store);
        self.saves.push(move || {
            if let Err(error) = store.save_output_device(device.as_ref()) {
                tracing::warn!(%error, "could not save the chosen audio output");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use loom_domain::OutputDeviceId;

    use crate::SettingsStore;
    use crate::fixtures::{FakeConnector, MemorySettings};
    use crate::shell::test_support::{manual_runtime, startup};

    #[test]
    fn remembering_an_output_device_applies_it_and_saves_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let store = Arc::new(MemorySettings::default());
        let settings_store: Arc<dyn SettingsStore> = store.clone();
        let (mut runtime, executor) = manual_runtime(
            startup(),
            Arc::new(FakeConnector::default()),
            settings_store,
        );
        runtime.frame(0.0);
        let device = OutputDeviceId::try_from("headphones")?;
        runtime.update(|shell, _| shell.remember_output_device(Some(device.clone())));
        assert_eq!(runtime.state.output_device, Some(device.clone()));
        assert_eq!(store.saved_output_device(), None);
        executor.run_pending();
        runtime.frame(0.0);
        assert_eq!(store.saved_output_device(), Some(device));
        Ok(())
    }
}
