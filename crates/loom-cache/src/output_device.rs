use loom_domain::OutputDeviceId;
use rusqlite::OptionalExtension;

use crate::database::Database;
use crate::error::{CacheError, InvalidRow};

const SELECT_DEVICE: &str = "SELECT device FROM output_device WHERE id = 1";
const UPSERT_DEVICE: &str = "INSERT INTO output_device (id, device) VALUES (1, ?1)      ON CONFLICT (id) DO UPDATE SET device = excluded.device";
const DELETE_DEVICE: &str = "DELETE FROM output_device WHERE id = 1";

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the query fails or the stored device is not
    /// a valid identifier.
    #[tracing::instrument(skip_all)]
    pub fn output_device(&self) -> Result<Option<OutputDeviceId>, CacheError> {
        let stored: Option<String> = self
            .connection
            .query_row(SELECT_DEVICE, [], |row| row.get(0))
            .optional()?;
        stored
            .map(|device| OutputDeviceId::try_from(device).map_err(InvalidRow::from))
            .transpose()
            .map_err(CacheError::from)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the write fails.
    #[tracing::instrument(skip_all)]
    pub fn save_output_device(&self, device: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        match device {
            Some(device) => self.connection.execute(UPSERT_DEVICE, [device.as_ref()])?,
            None => self.connection.execute(DELETE_DEVICE, [])?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use loom_domain::OutputDeviceId;

    use crate::database::Database;
    use crate::test_support::TemporaryDatabase;

    const HEADPHONES: &str = "wasapi:headphones";
    const SPEAKERS: &str = "wasapi:speakers";

    #[test]
    fn a_fresh_database_uses_the_system_default_output() -> Result<(), Box<dyn Error>> {
        assert_eq!(Database::open_in_memory()?.output_device()?, None);

        Ok(())
    }

    #[test]
    fn a_chosen_output_survives_reopening_the_database() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        let headphones = OutputDeviceId::try_from(HEADPHONES)?;
        Database::open(&temporary.path)?.save_output_device(Some(&headphones))?;

        assert_eq!(
            Database::open(&temporary.path)?.output_device()?,
            Some(headphones)
        );

        Ok(())
    }

    #[test]
    fn choosing_again_replaces_or_clears_the_output() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let speakers = OutputDeviceId::try_from(SPEAKERS)?;
        database.save_output_device(Some(&OutputDeviceId::try_from(HEADPHONES)?))?;

        database.save_output_device(Some(&speakers))?;
        assert_eq!(database.output_device()?, Some(speakers));

        database.save_output_device(None)?;
        assert_eq!(database.output_device()?, None);

        Ok(())
    }
}
