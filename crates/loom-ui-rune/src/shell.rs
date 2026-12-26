use rune::{App, AppSpec, Cx, El, col};

const APP_NAME: &str = "Loom";
const INITIAL_SIZE: (f32, f32) = (1280.0, 800.0);
const SHELL_KEY: &str = "app-shell";

#[derive(Debug, Default)]
pub struct Shell;

#[must_use]
pub fn app(shell: Shell) -> App<Shell> {
    AppSpec::new(APP_NAME, INITIAL_SIZE, Shell::default, view).with_state(shell)
}

fn view(_: &Shell, _: &mut Cx<Shell>) -> El {
    col().key(SHELL_KEY).w_full().h_full()
}

#[cfg(test)]
mod tests {
    use super::{INITIAL_SIZE, SHELL_KEY, Shell, app};

    #[test]
    fn the_shell_fills_the_window() {
        let mut runtime = app(Shell).headless_runtime(
            INITIAL_SIZE,
            rune::Env {
                system_dark: true,
                scale: 2.0,
            },
        );
        runtime.frame(0.0);
        assert_eq!(
            runtime.presented(SHELL_KEY).map(|(rect, ..)| rect),
            Some([0.0, 0.0, INITIAL_SIZE.0, INITIAL_SIZE.1]),
        );
    }
}
