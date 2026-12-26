use std::time::Duration;

use loom_domain::WindowMaterial;
use loom_ui_rune::{SaveJob, app};

const SAVE_MS_ENV: &str = "LOOM_RUNE_SAVE_MS";
const MATERIAL_SHORTCUT: char = 'k';

fn main() {
    app(WindowMaterial::Opaque, save_job())
        .on_key_capture(|shell, event, tx| {
            if !event.is_command(MATERIAL_SHORTCUT) {
                return false;
            }
            let next = match shell.material {
                WindowMaterial::Opaque => WindowMaterial::Blurred,
                WindowMaterial::Blurred => WindowMaterial::Glass,
                WindowMaterial::Glass => WindowMaterial::Opaque,
            };
            shell.set_material(next, tx);
            true
        })
        .run();
}

fn save_job() -> Option<SaveJob> {
    let value = std::env::var(SAVE_MS_ENV).ok()?;
    let millis = match value.parse::<u64>() {
        Ok(millis) => millis,
        Err(error) => {
            tracing::warn!(%error, "ignoring invalid {SAVE_MS_ENV}");
            return None;
        }
    };
    let job: SaveJob = Box::new(move || {
        std::thread::sleep(Duration::from_millis(millis));
    });
    Some(job)
}
