use loom_domain::CredentialKind;
use rune::{
    Align, El, Key, SecretInput, Spring, TextEdit, TextStyle, Tx, col, el, icon, row, text,
};

use super::super::Shell;
use super::super::screen::Screen;
mod submit;

use submit::submit_button;

use super::{
    API_KEY_INPUT_ID, API_KEY_METHOD_ID, ConnectForm, ConnectStatus, ERROR_ID, PASSWORD_INPUT_ID,
    PASSWORD_METHOD_ID, URL_INPUT_ID, USERNAME_INPUT_ID, select_credential_kind,
};
use crate::text_field::{secret_field, text_field_opt};
use crate::theme::{gpui_scaled_text_style, gpui_text_style};
use crate::{ActiveTheme, Choice, IconName, Palette, Rgba, segmented, shadow_sm};

const TITLE: &str = "Connect to a server";
const SUBTITLE: &str =
    "Loom streams from Subsonic and OpenSubsonic servers like Navidrome, Gonic, and Airsonic.";
const URL_LABEL: &str = "Server URL";
const USERNAME_LABEL: &str = "Username";
const PASSWORD_LABEL: &str = "Password";
const API_KEY_LABEL: &str = "API key";
const METHOD_LABEL: &str = "Sign in with";
const PASSWORD_METHOD_LABEL: &str = "Password";
const API_KEY_METHOD_LABEL: &str = "API key";
const SUBMIT_LABEL: &str = "Connect";
const CONNECTING_LABEL: &str = "Connecting…";
const URL_PLACEHOLDER: &str = "https://music.example.com";

const CARD_WIDTH: f32 = 420.0;
const CARD_PADDING: f32 = 32.0;
const CARD_RADIUS: f32 = 16.0;
const CARD_BORDER: f32 = 1.0;
const SECTION_GAP: f32 = 24.0;
const FIELD_GAP: f32 = 16.0;
const LABEL_GAP: f32 = 6.0;
const ICON_BOX_SIZE: f32 = 40.0;
const ICON_BOX_RADIUS: f32 = 10.0;
const ICON_BOX_MARGIN_BOTTOM: f32 = 16.0;
const ICON_SIZE: f32 = 20.0;
const TITLE_SIZE: f32 = 26.0;
const TITLE_WEIGHT: f32 = 700.0;
const BODY_SIZE: f32 = 14.0;
const BODY_WEIGHT: f32 = 400.0;
const ERROR_TITLE_WEIGHT: f32 = 600.0;
const LABEL_SIZE: f32 = 13.0;
const LABEL_WEIGHT: f32 = 500.0;
const ERROR_PADDING: f32 = 12.0;
const ERROR_RADIUS: f32 = 10.0;
const ERROR_BORDER: f32 = 1.0;
const ERROR_DOT_SIZE: f32 = 8.0;
const INPUT_HEIGHT: f32 = 32.0;
const INPUT_PADDING_X: f32 = 10.0;
const INPUT_RADIUS: f32 = 6.0;
const INPUT_BORDER: f32 = 1.0;
const INPUT_SIZE: f32 = 14.0;
const INPUT_WEIGHT: f32 = 400.0;
const INPUT_LINE_HEIGHT: f32 = 20.0;
const BUTTON_SIZE: f32 = 14.0;
const BUTTON_WEIGHT: f32 = 400.0;
const BUTTON_LINE_HEIGHT_FACTOR: f32 = 1.25;
const FOCUS_RING_WIDTH: f32 = 3.0;
const FOCUS_RING_OFFSET: f32 = 1.0;
const FOCUS_RING_OPACITY: f32 = 0.5;

const INPUT_FONT: TextStyle = TextStyle::new(INPUT_SIZE, INPUT_WEIGHT).lh(INPUT_LINE_HEIGHT);

struct Styles {
    title: TextStyle,
    body: TextStyle,
    error_title: TextStyle,
    label: TextStyle,
    error_body: TextStyle,
    button: TextStyle,
}

impl Styles {
    fn new(scale: f32) -> Self {
        Self {
            title: gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale),
            body: gpui_text_style(BODY_SIZE, BODY_WEIGHT, scale),
            error_title: gpui_text_style(BODY_SIZE, ERROR_TITLE_WEIGHT, scale),
            label: gpui_text_style(LABEL_SIZE, LABEL_WEIGHT, scale),
            error_body: gpui_text_style(LABEL_SIZE, BODY_WEIGHT, scale),
            button: gpui_scaled_text_style(
                BUTTON_SIZE,
                BUTTON_WEIGHT,
                BUTTON_LINE_HEIGHT_FACTOR,
                scale,
            ),
        }
    }
}

pub(crate) fn render(shell: &Shell, theme: &ActiveTheme, scale: f32) -> El {
    let Screen::Connect(form) = &shell.screen else {
        return el();
    };
    let connecting = form.status == ConnectStatus::Connecting;
    let styles = Styles::new(scale);
    let palette = &theme.palette;
    let card = col()
        .key("connect-card")
        .w(CARD_WIDTH)
        .padding(CARD_PADDING)
        .gap(SECTION_GAP)
        .fill(palette.surface.into())
        .border_layout()
        .border(CARD_BORDER, palette.border.into())
        .radius(CARD_RADIUS)
        .child(header(palette, &styles))
        .child(fields(form, connecting, theme, &styles, scale))
        .children(failure(form.status, palette, &styles))
        .child(submit_button(connecting, theme, &styles));
    col()
        .key("connect-screen")
        .w_full()
        .h_full()
        .center()
        .on_key_preview(|_: &mut Shell, event, _| event.key == Key::Escape)
        .child(shadow_sm(card))
}

fn header(palette: &Palette, styles: &Styles) -> El {
    col()
        .gap(LABEL_GAP)
        .child(
            row()
                .key("connect-icon-box")
                .size(ICON_BOX_SIZE, ICON_BOX_SIZE)
                .mb(ICON_BOX_MARGIN_BOTTOM)
                .center()
                .radius(ICON_BOX_RADIUS)
                .fill(palette.icon_surface.into())
                .child(icon(IconName::Server.icon(), ICON_SIZE).color(palette.text.into())),
        )
        .child(
            text(TITLE)
                .key("connect-title")
                .font(styles.title)
                .color(palette.text.into()),
        )
        .child(
            text(SUBTITLE)
                .key("connect-subtitle")
                .w_full()
                .wrap()
                .font(styles.body)
                .color(palette.muted_text.into()),
        )
}

fn fields(
    form: &ConnectForm,
    connecting: bool,
    theme: &ActiveTheme,
    styles: &Styles,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let url = input_box(
        text_field_opt(&form.url, INPUT_FONT, URL_LABEL, url_lens).key(URL_INPUT_ID),
        theme,
        connecting,
    )
    .placeholder(URL_PLACEHOLDER, theme.input_colors().placeholder.into());
    let method = row()
        .key("connect-method-row")
        .items_center()
        .justify_between()
        .child(
            text(METHOD_LABEL)
                .key("connect-method-label")
                .font(styles.label)
                .color(palette.text.into()),
        )
        .child(segmented::<Shell, CredentialKind>(
            [
                Choice {
                    value: CredentialKind::Password,
                    id: PASSWORD_METHOD_ID,
                    label: PASSWORD_METHOD_LABEL,
                },
                Choice {
                    value: CredentialKind::ApiKey,
                    id: API_KEY_METHOD_ID,
                    label: API_KEY_METHOD_LABEL,
                },
            ],
            form.credential_kind,
            palette,
            scale,
            select_credential_kind,
        ));
    col()
        .gap(FIELD_GAP)
        .child(field(URL_LABEL, "connect-url-label", url, palette, styles))
        .child(method)
        .children(credential_fields(form, connecting, theme, styles))
}

fn credential_fields(
    form: &ConnectForm,
    connecting: bool,
    theme: &ActiveTheme,
    styles: &Styles,
) -> Vec<El> {
    let palette = &theme.palette;
    match form.credential_kind {
        CredentialKind::Password => vec![
            field(
                USERNAME_LABEL,
                "connect-username-label",
                input_box(
                    text_field_opt(&form.username, INPUT_FONT, USERNAME_LABEL, username_lens)
                        .key(USERNAME_INPUT_ID),
                    theme,
                    connecting,
                ),
                palette,
                styles,
            ),
            field(
                PASSWORD_LABEL,
                "connect-password-label",
                input_box(
                    secret_field(&form.password, INPUT_FONT, PASSWORD_LABEL, password_lens)
                        .key(PASSWORD_INPUT_ID),
                    theme,
                    connecting,
                ),
                palette,
                styles,
            ),
        ],
        CredentialKind::ApiKey => vec![field(
            API_KEY_LABEL,
            "connect-api-key-label",
            input_box(
                secret_field(&form.api_key, INPUT_FONT, API_KEY_LABEL, api_key_lens)
                    .key(API_KEY_INPUT_ID),
                theme,
                connecting,
            ),
            palette,
            styles,
        )],
    }
}

fn field(
    label_text: &'static str,
    label_key: &'static str,
    input: El,
    palette: &Palette,
    styles: &Styles,
) -> El {
    col()
        .gap(LABEL_GAP)
        .child(
            text(label_text)
                .key(label_key)
                .font(styles.label)
                .color(palette.text.into()),
        )
        .child(input)
}

fn input_box(element: El, theme: &ActiveTheme, connecting: bool) -> El {
    let colors = if connecting {
        theme.disabled_input_colors()
    } else {
        theme.input_colors()
    };
    let ring = Rgba {
        a: FOCUS_RING_OPACITY,
        ..colors.ring
    };
    let input = element
        .w_full()
        .h(INPUT_HEIGHT)
        .px(INPUT_PADDING_X)
        .align_y(Align::Center)
        .fill(colors.background.into())
        .border_layout()
        .border(INPUT_BORDER, colors.border.into())
        .radius(INPUT_RADIUS)
        .color(colors.foreground.into())
        .aria_disabled(connecting)
        .read_only(connecting)
        .on_submit(|shell: &mut Shell, _: &mut Tx| shell.submit_connect())
        .motion(Spring::NONE);
    if connecting {
        return input.no_focus_ring();
    }
    input
        .focus_border(colors.ring.into())
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, ring.into())
        .focus_ring_always()
}

fn failure(status: ConnectStatus, palette: &Palette, styles: &Styles) -> Option<El> {
    let ConnectStatus::Failed(failure) = status else {
        return None;
    };
    Some(
        col()
            .key(ERROR_ID)
            .padding(ERROR_PADDING)
            .gap(LABEL_GAP)
            .radius(ERROR_RADIUS)
            .border_layout()
            .border(ERROR_BORDER, palette.danger_border.into())
            .fill(palette.danger_surface.into())
            .child(
                row()
                    .items_center()
                    .gap(LABEL_GAP)
                    .child(
                        el().size(ERROR_DOT_SIZE, ERROR_DOT_SIZE)
                            .radius(ERROR_DOT_SIZE / 2.0)
                            .fill(palette.danger.into()),
                    )
                    .child(
                        text(failure.title())
                            .font(styles.error_title)
                            .color(palette.danger_text.into()),
                    ),
            )
            .child(
                text(failure.to_string())
                    .w_full()
                    .wrap()
                    .font(styles.error_body)
                    .color(palette.danger_text.into()),
            ),
    )
}

fn url_lens(shell: &mut Shell) -> Option<&mut TextEdit> {
    match &mut shell.screen {
        Screen::Connect(form) => Some(&mut form.url),
        Screen::Library { .. } => None,
    }
}

fn username_lens(shell: &mut Shell) -> Option<&mut TextEdit> {
    match &mut shell.screen {
        Screen::Connect(form) => Some(&mut form.username),
        Screen::Library { .. } => None,
    }
}

fn password_lens(shell: &mut Shell) -> Option<&mut SecretInput> {
    match &mut shell.screen {
        Screen::Connect(form) => Some(&mut form.password),
        Screen::Library { .. } => None,
    }
}

fn api_key_lens(shell: &mut Shell) -> Option<&mut SecretInput> {
    match &mut shell.screen {
        Screen::Connect(form) => Some(&mut form.api_key),
        Screen::Library { .. } => None,
    }
}
