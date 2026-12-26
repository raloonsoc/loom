use loom_ui_rune::{APP_SHELL_CONTEXT, INPUT_CONTEXT, keymap, text_field};
use rune::{Cx, El, Env, Key, KeyEvent, KeyPlatform, Mods, Runtime, TextEdit, TextStyle, col};

const WINDOW_SIZE: (f32, f32) = (400.0, 120.0);
const FIELD_STYLE: (f32, f32) = (14.0, 400.0);
const FIELD_SIZE: (f32, f32) = (240.0, 24.0);

#[derive(Default)]
struct TypingState {
    recorded: Vec<String>,
    edit: TextEdit,
}

fn typing_view(state: &TypingState, _: &mut Cx<TypingState>) -> El {
    let mut root = col()
        .key("root")
        .key_context(APP_SHELL_CONTEXT)
        .size(WINDOW_SIZE.0, WINDOW_SIZE.1)
        .child(
            text_field(
                &state.edit,
                TextStyle::new(FIELD_STYLE.0, FIELD_STYLE.1),
                "Field",
                |s: &mut TypingState| &mut s.edit,
            )
            .key("field")
            .size(FIELD_SIZE.0, FIELD_SIZE.1),
        );
    for binding in keymap().bindings() {
        let Some(action) = binding.action.clone() else {
            continue;
        };
        let recorded_id = action.clone();
        root = root.on_action_id(action, move |state: &mut TypingState, _| {
            state.recorded.push(recorded_id.clone());
            true
        });
    }
    root
}

#[test]
fn typing_keys_in_a_text_field_inserts_text_and_records_no_action() {
    let mut runtime = Runtime::new(
        TypingState::default(),
        typing_view,
        WINDOW_SIZE,
        Env::default(),
    )
    .with_keymap(keymap());
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.frame(0.0);
    runtime.update(|_, tx| tx.focus("field", false));
    runtime.frame(0.0);
    assert!(
        runtime.active_key_context().has_tag(INPUT_CONTEXT),
        "a text field carries the Input context"
    );

    for (typed, expected) in [(" ", " "), ("p", " p"), ("n", " pn")] {
        runtime.state.recorded.clear();
        runtime.key(KeyEvent {
            key: Key::Text(typed.to_owned()),
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        assert!(
            runtime.state.recorded.is_empty(),
            "typing {typed:?} fired {:?}",
            runtime.state.recorded
        );
        assert_eq!(runtime.state.edit.text, expected);
    }
}
