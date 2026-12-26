use rune::a11y::Role;

use super::super::{API_KEY_INPUT_ID, API_KEY_METHOD_ID};
use super::{click, fill_password_form, open_form, type_into};
use crate::fixtures::{VALID_URL, WRONG_API_KEY, WRONG_PASSWORD};
use crate::shell::Shell;
use rune::Runtime;

fn accessibility_text(runtime: &Runtime<Shell>) -> String {
    let tree = runtime.accessibility_tree();
    let mut collected = String::new();
    for (_, node) in &tree.nodes {
        if let Some(label) = node.label() {
            collected.push_str(label);
            collected.push('\n');
        }
        if let Some(value) = node.value() {
            collected.push_str(value);
            collected.push('\n');
        }
    }
    collected
}

#[test]
fn secrets_are_not_in_the_accessibility_tree() {
    let (mut runtime, _, _) = open_form();
    fill_password_form(&mut runtime, VALID_URL, WRONG_PASSWORD);
    let tree = runtime.accessibility_tree();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.role() == Role::PasswordInput),
        "the password field is a password input"
    );
    let exposed = accessibility_text(&runtime);
    assert!(!exposed.contains(WRONG_PASSWORD));

    click(&mut runtime, API_KEY_METHOD_ID);
    type_into(&mut runtime, API_KEY_INPUT_ID, WRONG_API_KEY);
    let exposed = accessibility_text(&runtime);
    assert!(!exposed.contains(WRONG_API_KEY));
    assert!(!exposed.contains(WRONG_PASSWORD));
}
