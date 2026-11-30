//! The desktops' own looks, as [`Theme`]s that follow the system accent.
//!
//! Each colour is the desktop's published value, composited over the
//! window's base colour where the original is translucent.

use crate::theme::*;
use crate::Color;

/// A desktop's look, in a dark and a light variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Windows 11 (WinUI 3, Fluent 2).
    Fluent,
    /// macOS (AppKit).
    Mac,
    /// KDE Plasma 6 (Breeze).
    Breeze,
    /// GNOME (libadwaita).
    Adwaita,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Fluent, Preset::Mac, Preset::Breeze, Preset::Adwaita];

    pub fn theme(self, dark: bool) -> Theme {
        match (self, dark) {
            (Preset::Fluent, true) => fluent_dark(),
            (Preset::Fluent, false) => fluent_light(),
            (Preset::Mac, true) => mac_dark(),
            (Preset::Mac, false) => mac_light(),
            (Preset::Breeze, true) => breeze_dark(),
            (Preset::Breeze, false) => breeze_light(),
            (Preset::Adwaita, true) => adwaita_dark(),
            (Preset::Adwaita, false) => adwaita_light(),
        }
    }
}

fn glyph(main: Color) -> GlyphColors {
    GlyphColors { main, back: None }
}

fn plated(main: Color, back: Color) -> GlyphColors {
    GlyphColors { main, back: Some(back) }
}

/// Toolbar icons: `secondary` at rest, `text` under the pointer.
fn icons(secondary: Color, text: Color, disabled: Color) -> States<GlyphColors> {
    States { hover: Some(glyph(text)), disabled: Some(glyph(disabled)), ..States::same(glyph(secondary)) }
}

/// WinUI 3 metrics: 4 px controls, 8 px windows, 1 px strokes.
fn fluent_metrics() -> Metrics {
    Metrics {
        button_radius: 4.0,
        window_radius: 8.0,
        overlay_radius: 8.0,
        spacing: 8.0,
        padding: 8.0,
        border_width: 1.0,
        icon_size: 16.0,
        control_height: 32.0,
        controls: ControlStyle::Fluent,
    }
}

/// Segoe UI Variable at the 14 px body size.
fn fluent_fonts() -> Fonts {
    Fonts {
        family: "Segoe UI Variable".into(),
        // Segoe UI Variable's file is `SegUIVar.ttf`, for a lookup that
        // goes by file name; before Windows 11 only Segoe UI exists.
        fallbacks: vec!["SegUIVar".into(), "Segoe UI".into()],
        size: 10.5,
    }
}

/// WinUI 3 dark. The colours are the Fluent 2 neutral tokens
/// (`SolidBackgroundFillColorBase`, `ControlFillColorDefault`,
/// `ControlStrokeColorDefault`…) composited over the #202020 base, so they
/// are right without a backdrop; with one, [`Theme::backdrop`] uses the
/// translucent tokens themselves.
pub fn fluent_dark() -> Theme {
    let text = Color::WHITE;
    let secondary = Color::grey(0xcc); // TextFillColorSecondary #C5FFFFFF
    let disabled = Color::grey(0x71); // TextFillColorDisabled #5DFFFFFF
    let control = Color::grey(0x2d); // ControlFillColorDefault #0FFFFFFF
    let control_hover = Color::grey(0x32); // ControlFillColorSecondary #15FFFFFF
    let control_pressed = Color::grey(0x27); // ControlFillColorTertiary #08FFFFFF
    let control_disabled = Color::grey(0x2a); // ControlFillColorDisabled #0BFFFFFF
    let stroke = Color::grey(0x3c); // ControlStrokeColorDefault #12FFFFFF (its bottom edge, #18FFFFFF, is #41)
    let surface_stroke = Color::grey(0x42); // SurfaceStrokeColorDefault #66757575
    let accent = WINDOWS_BLUE.fill(true);
    let button = |back: Color, text: Color| ButtonColors { back, border: stroke, text };
    let edit = |back: Color, border: Color, text: Color| EditColors { back, border, text };
    Theme {
        name: "Fluent Dark".into(),
        dark: true,
        window: WindowColors {
            back: Color::grey(0x20),
            text,
            text_disabled: disabled,
            border: surface_stroke,
            caption: None,
            caption_text: None,
            client_back: Color::grey(0x28), // LayerFillColorDefault #4C3A3A3A
            separator: Color::grey(0x32),   // DividerStrokeColorDefault #15FFFFFF
        },
        button: States {
            normal: button(control, text),
            hover: Some(button(control_hover, text)),
            pressed: Some(button(control_pressed, secondary)),
            disabled: Some(button(control_disabled, disabled)),
            focused: None,
        },
        edit: States {
            normal: edit(control, stroke, text),
            hover: Some(edit(control_hover, stroke, text)),
            pressed: None,
            disabled: Some(edit(control_disabled, stroke, disabled)),
            // ControlFillColorInputActive #B31E1E1E, with the accent line.
            focused: Some(edit(Color::grey(0x1f), accent, text)),
        },
        caption_button: States {
            normal: glyph(text),
            // SubtleFillColorSecondary / Tertiary.
            hover: Some(plated(text, control)),
            pressed: Some(plated(secondary, Color::grey(0x29))),
            disabled: Some(glyph(disabled)),
            focused: None,
        },
        icon: icons(secondary, text, disabled),
        overlay: OverlayColors {
            back: Color::grey(0x2c), // AcrylicInAppFillColorDefault tint
            text,
            border: surface_stroke,
        },
        accent,
        accent_system: true,
        accent_text: Color::BLACK,     // TextOnAccentFillColorPrimary
        link: WINDOWS_BLUE.text(true), // AccentTextFillColorPrimary
        selection: WINDOWS_BLUE.base.with_alpha(0xb0),
        error: Color::rgb(0xff, 0x99, 0xa4),   // SystemFillColorCritical
        warning: Color::rgb(0xfc, 0xe1, 0x00), // SystemFillColorCaution
        success: Color::rgb(0x6c, 0xcb, 0x5f), // SystemFillColorSuccess
        metrics: fluent_metrics(),
        fonts: fluent_fonts(),
        backdrop: BackdropFills {
            window: Some(Color::TRANSPARENT),
            client: Some(Color::rgba(0x3a, 0x3a, 0x3a, 0x4c)), // LayerFillColorDefault
            edit: Some(Color::rgba(0xff, 0xff, 0xff, 0x0f)),   // ControlFillColorDefault
            overlay: Some(Color::rgba(0x2c, 0x2c, 0x2c, 0x60)),
            ..BackdropFills::default()
        },
    }
}

/// WinUI 3 light, from the same tokens over the #F3F3F3 base.
pub fn fluent_light() -> Theme {
    let text = Color::grey(0x1a); // TextFillColorPrimary #E4000000
    let secondary = Color::grey(0x5c); // TextFillColorSecondary #9E000000
    let disabled = Color::grey(0x9b); // TextFillColorDisabled #5C000000
    let control = Color::grey(0xfb); // ControlFillColorDefault #B3FFFFFF
    let control_hover = Color::grey(0xf6); // ControlFillColorSecondary #80F9F9F9
    let control_pressed = Color::grey(0xf5); // ControlFillColorTertiary #4DF9F9F9
    let stroke = Color::grey(0xe5); // ControlStrokeColorDefault #0F000000 (#EC) and its bottom edge (#D3) as one
    let surface_stroke = Color::grey(0xc1); // SurfaceStrokeColorDefault #66757575
    let accent = WINDOWS_BLUE.fill(false);
    let button = |back: Color, text: Color| ButtonColors { back, border: stroke, text };
    let edit = |back: Color, border: Color, text: Color| EditColors { back, border, text };
    Theme {
        name: "Fluent Light".into(),
        dark: false,
        window: WindowColors {
            back: Color::grey(0xf3),
            text,
            text_disabled: disabled,
            border: surface_stroke,
            caption: None,
            caption_text: None,
            client_back: Color::grey(0xf9), // LayerFillColorDefault #80FFFFFF
            separator: Color::grey(0xe0),   // DividerStrokeColorDefault
        },
        button: States {
            normal: button(control, text),
            hover: Some(button(control_hover, text)),
            pressed: Some(button(control_pressed, secondary)),
            disabled: Some(button(control_pressed, disabled)),
            focused: None,
        },
        edit: States {
            normal: edit(control, stroke, text),
            hover: Some(edit(control_hover, stroke, text)),
            pressed: None,
            disabled: Some(edit(control_pressed, stroke, disabled)),
            focused: Some(edit(Color::WHITE, accent, text)), // ControlFillColorInputActive
        },
        caption_button: States {
            normal: glyph(text),
            hover: Some(plated(text, Color::grey(0xea))),
            pressed: Some(plated(secondary, Color::grey(0xed))),
            disabled: Some(glyph(disabled)),
            focused: None,
        },
        icon: icons(secondary, text, disabled),
        overlay: OverlayColors {
            back: Color::grey(0xfc), // AcrylicInAppFillColorDefault tint
            text,
            border: surface_stroke,
        },
        accent,
        accent_system: true,
        accent_text: Color::WHITE,
        link: WINDOWS_BLUE.text(false),
        selection: WINDOWS_BLUE.base.with_alpha(0x60),
        error: Color::rgb(0xc4, 0x2b, 0x1c),
        warning: Color::rgb(0x9d, 0x5d, 0x00),
        success: Color::rgb(0x0f, 0x7b, 0x0f), // SystemFillColorSuccess
        metrics: fluent_metrics(),
        fonts: fluent_fonts(),
        backdrop: BackdropFills {
            window: Some(Color::TRANSPARENT),
            client: Some(Color::rgba(0xff, 0xff, 0xff, 0x80)), // LayerFillColorDefault
            edit: Some(Color::rgba(0xff, 0xff, 0xff, 0xb3)),   // ControlFillColorDefault
            overlay: Some(Color::rgba(0xfc, 0xfc, 0xfc, 0x80)),
            ..BackdropFills::default()
        },
    }
}

/// AppKit's metrics: 6 pt push buttons, 10 pt windows, 8 pt menus, 24 pt
/// controls.
fn mac_metrics() -> Metrics {
    Metrics {
        button_radius: 6.0,
        window_radius: 10.0,
        overlay_radius: 8.0,
        spacing: 8.0,
        padding: 6.0,
        border_width: 1.0,
        icon_size: 16.0,
        control_height: 24.0,
        controls: ControlStyle::Mac,
    }
}

/// SF at the 13 pt body.
fn mac_fonts() -> Fonts {
    Fonts {
        // The first of these that is installed; on macOS an application may
        // know better where the interface face is.
        family: "SF Pro".into(),
        fallbacks: vec!["SF Pro Text".into(), "Helvetica Neue".into(), "Inter".into()],
        size: 9.75,
    }
}

/// `controlAccentColor`'s default blue, light and dark.
const MAC_BLUE_LIGHT: Color = Color::rgb(0x00, 0x7a, 0xff);
const MAC_BLUE_DARK: Color = Color::rgb(0x0a, 0x84, 0xff);

/// macOS dark (Dark Aqua): AppKit's semantic colours composited over
/// `windowBackgroundColor` (#323232): `labelColor` 85 % white,
/// `secondaryLabelColor` 55 %, `tertiaryLabelColor` 25 %, `separatorColor`
/// 10 %, `controlBackgroundColor` #1E1E1E.
pub fn mac_dark() -> Theme {
    let text = Color::grey(0xdf);
    let secondary = Color::grey(0x9b);
    // Hints and captions are drawn in this colour too, so it sits between
    // tertiary and secondary label: readable over a vibrancy material.
    let disabled = Color::grey(0x88);
    let content = Color::grey(0x1e);
    let edge = Color::grey(0x3d);
    let button = |back: Color, text: Color| ButtonColors { back, border: Color::grey(0x5e), text };
    let edit = |back: Color, border: Color, text: Color| EditColors { back, border, text };
    Theme {
        name: "macOS Dark".into(),
        dark: true,
        window: WindowColors {
            back: Color::grey(0x32),
            text,
            text_disabled: disabled,
            border: Color::grey(0x4a),
            caption: None,
            caption_text: None,
            client_back: Color::grey(0x2a),
            separator: Color::grey(0x47),
        },
        button: States {
            normal: button(Color::grey(0x56), text), // a push button's bezel
            // Dark Aqua lightens a bezel when it is pressed.
            hover: Some(button(Color::grey(0x5c), text)),
            pressed: Some(button(Color::grey(0x6a), Color::WHITE)),
            disabled: Some(button(Color::grey(0x40), disabled)),
            focused: None,
        },
        edit: States {
            normal: edit(content, edge, text),
            hover: None,
            pressed: None,
            disabled: Some(edit(Color::grey(0x28), edge, disabled)),
            focused: Some(edit(content, MAC_BLUE_DARK, text)),
        },
        caption_button: States {
            normal: glyph(secondary),
            hover: Some(plated(text, Color::grey(0x45))),
            pressed: Some(plated(text, Color::grey(0x50))),
            disabled: Some(glyph(disabled)),
            focused: None,
        },
        icon: icons(secondary, text, disabled),
        overlay: OverlayColors {
            back: Color::grey(0x2c), // the menu material's tint
            text,
            border: Color::grey(0x55),
        },
        accent: MAC_BLUE_DARK,
        accent_system: true,
        accent_text: Color::WHITE,
        link: Color::rgb(0x41, 0x9c, 0xff), // linkColor
        selection: MAC_BLUE_DARK.with_alpha(0x80),
        error: Color::rgb(0xff, 0x45, 0x3a),   // systemRed
        warning: Color::rgb(0xff, 0x9f, 0x0a), // systemOrange
        success: Color::rgb(0x30, 0xd1, 0x58), // systemGreen
        metrics: mac_metrics(),
        fonts: mac_fonts(),
        // Vibrancy: the material is the window's background; content areas
        // stay dark enough to read on, as in Notes or Finder.
        backdrop: BackdropFills {
            window: Some(Color::TRANSPARENT),
            client: Some(Color::rgba(0xff, 0xff, 0xff, 0x0a)),
            edit: Some(Color::rgba(0x00, 0x00, 0x00, 0x40)),
            overlay: Some(Color::rgba(0x28, 0x28, 0x28, 0x80)),
            ..BackdropFills::default()
        },
    }
}

/// macOS light (Aqua), from the same semantic colours over
/// `windowBackgroundColor` (#ECECEC): `labelColor` 85 % black,
/// `secondaryLabelColor` 50 %, `separatorColor` 10 %, white content.
pub fn mac_light() -> Theme {
    let text = Color::grey(0x26);
    let secondary = Color::grey(0x6e);
    // As in the dark one: hints use it, and over the light material (greyer
    // than #ECECEC on a dark desktop) 0x9a was hard to read.
    let disabled = Color::grey(0x7c);
    let button = |back: Color, text: Color| ButtonColors { back, border: Color::grey(0xc8), text };
    let edit = |back: Color, border: Color, text: Color| EditColors { back, border, text };
    Theme {
        name: "macOS Light".into(),
        dark: false,
        window: WindowColors {
            back: Color::grey(0xec),
            text,
            text_disabled: disabled,
            border: Color::grey(0xc0),
            caption: None,
            caption_text: None,
            client_back: Color::grey(0xf5),
            separator: Color::grey(0xd4),
        },
        button: States {
            normal: button(Color::WHITE, text),
            hover: Some(button(Color::grey(0xfa), text)),
            // Aqua darkens a bezel when it is pressed.
            pressed: Some(button(Color::grey(0xdc), text)),
            disabled: Some(button(Color::grey(0xf4), disabled)),
            focused: None,
        },
        edit: States {
            normal: edit(Color::WHITE, Color::grey(0xc8), text),
            hover: None,
            pressed: None,
            disabled: Some(edit(Color::grey(0xf4), Color::grey(0xd8), disabled)),
            focused: Some(edit(Color::WHITE, MAC_BLUE_LIGHT, text)),
        },
        caption_button: States {
            normal: glyph(secondary),
            hover: Some(plated(text, Color::grey(0xdd))),
            pressed: Some(plated(text, Color::grey(0xd2))),
            disabled: Some(glyph(disabled)),
            focused: None,
        },
        icon: icons(secondary, text, disabled),
        overlay: OverlayColors { back: Color::grey(0xf6), text, border: Color::grey(0xc6) },
        accent: MAC_BLUE_LIGHT,
        accent_system: true,
        accent_text: Color::WHITE,
        link: Color::rgb(0x00, 0x68, 0xda), // linkColor
        selection: MAC_BLUE_LIGHT.with_alpha(0x50),
        // The accessible variants: plain systemRed and systemOrange are too
        // pale for text on a light window.
        error: Color::rgb(0xd7, 0x00, 0x15),
        warning: Color::rgb(0xa0, 0x4f, 0x00),
        success: Color::rgb(0x24, 0x8a, 0x3d), // systemGreen, accessible
        metrics: mac_metrics(),
        fonts: mac_fonts(),
        backdrop: BackdropFills {
            window: Some(Color::TRANSPARENT),
            client: Some(Color::rgba(0xff, 0xff, 0xff, 0x50)),
            edit: Some(Color::rgba(0xff, 0xff, 0xff, 0xb0)),
            overlay: Some(Color::rgba(0xf6, 0xf6, 0xf6, 0x90)),
            ..BackdropFills::default()
        },
    }
}

/// Plasma's accent when the user picked none.
const BREEZE_BLUE: Color = Color::rgb(0x3d, 0xae, 0xe9);

/// The roles of a KDE colour scheme that Breeze draws with.
struct BreezeScheme {
    window: Color,
    view: Color,
    button: Color,
    header: Color,
    text: Color,
    inactive: Color,
    link: Color,
    error: Color,
    warning: Color,
    success: Color,
}

/// Breeze derives its outlines from the scheme: the text colour mixed into
/// the surface, 20 % for frames and 30 % for buttons. Hover and focus are
/// outlines in the accent.
fn breeze(name: &str, dark: bool, s: BreezeScheme) -> Theme {
    let frame = s.window.lerp(s.text, 0.2);
    let outline = s.button.lerp(s.text, 0.3);
    let disabled = s.window.lerp(s.text, 0.45);
    let button = |back: Color, border: Color| ButtonColors { back, border, text: s.text };
    let edit = |border: Color| EditColors { back: s.view, border, text: s.text };
    Theme {
        name: name.into(),
        dark,
        window: WindowColors {
            back: s.window,
            text: s.text,
            text_disabled: s.inactive,
            border: frame,
            caption: Some(s.header),
            caption_text: None,
            client_back: s.view,
            separator: frame,
        },
        button: States {
            normal: button(s.button, outline),
            hover: Some(button(s.button, BREEZE_BLUE)),
            pressed: Some(button(s.button.lerp(BREEZE_BLUE, 0.33), BREEZE_BLUE)),
            disabled: Some(ButtonColors { back: s.window, border: frame, text: disabled }),
            focused: None,
        },
        edit: States {
            normal: edit(frame),
            hover: Some(edit(BREEZE_BLUE)),
            pressed: None,
            disabled: Some(EditColors { back: s.window, border: frame, text: disabled }),
            focused: Some(edit(BREEZE_BLUE)),
        },
        caption_button: States {
            normal: glyph(s.text),
            hover: Some(plated(s.header, s.text)),
            pressed: Some(plated(s.header, s.inactive)),
            disabled: Some(glyph(disabled)),
            focused: None,
        },
        icon: icons(s.text.lerp(s.window, 0.15), s.text, disabled),
        overlay: OverlayColors { back: s.window, text: s.text, border: frame },
        accent: BREEZE_BLUE,
        accent_system: true,
        accent_text: Color::WHITE,
        link: s.link,
        selection: BREEZE_BLUE.with_alpha(0x90),
        error: s.error,
        warning: s.warning,
        success: s.success,
        metrics: Metrics {
            button_radius: 5.0,
            window_radius: 5.0,
            overlay_radius: 5.0,
            spacing: 6.0,
            padding: 6.0,
            border_width: 1.0,
            icon_size: 16.0,
            control_height: 32.0,
            controls: ControlStyle::Breeze,
        },
        fonts: Fonts { family: "Noto Sans".into(), fallbacks: vec!["Inter".into(), "DejaVu Sans".into()], size: 10.0 },
        backdrop: BackdropFills { window_alpha: 0.6, client_alpha: 0.7, ..BackdropFills::default() },
    }
}

/// Breeze Dark, from Plasma 6's `BreezeDark` colour scheme.
pub fn breeze_dark() -> Theme {
    let scheme = BreezeScheme {
        window: Color::rgb(0x20, 0x23, 0x26),
        view: Color::rgb(0x14, 0x16, 0x18),
        button: Color::rgb(0x29, 0x2c, 0x30),
        header: Color::rgb(0x29, 0x2c, 0x30),
        text: Color::rgb(0xfc, 0xfc, 0xfc),
        inactive: Color::rgb(0xa1, 0xa9, 0xb1),
        link: Color::rgb(0x1d, 0x99, 0xf3),
        // ForegroundNegative #da4453 is too dark for small text here.
        error: Color::rgb(0xe9, 0x64, 0x72),
        warning: Color::rgb(0xf6, 0x74, 0x00),
        success: Color::rgb(0x27, 0xae, 0x60),
    };
    breeze("Breeze Dark", true, scheme)
}

/// Breeze Light, from Plasma 6's `BreezeLight` colour scheme. Its warning
/// and success colours are darkened: the scheme's own are too pale for
/// small text on a light window.
pub fn breeze_light() -> Theme {
    let scheme = BreezeScheme {
        window: Color::rgb(0xef, 0xf0, 0xf1),
        view: Color::WHITE,
        button: Color::rgb(0xfc, 0xfc, 0xfc),
        header: Color::rgb(0xde, 0xe0, 0xe2),
        text: Color::rgb(0x23, 0x26, 0x29),
        inactive: Color::rgb(0x70, 0x7d, 0x8a),
        link: Color::rgb(0x29, 0x80, 0xb9),
        error: Color::rgb(0xbf, 0x2f, 0x3e),
        warning: Color::rgb(0xa8, 0x50, 0x00),
        success: Color::rgb(0x1a, 0x76, 0x41),
    };
    breeze("Breeze Light", false, scheme)
}

/// GNOME's default accent, `--accent-blue`.
const ADWAITA_BLUE: Color = Color::rgb(0x35, 0x84, 0xe4);

struct AdwaitaColors {
    window: Color,
    header: Color,
    card: Color,
    popover: Color,
    text: Color,
    link: Color,
    error: Color,
    warning: Color,
    success: Color,
}

/// libadwaita draws its controls in the text colour at a low opacity:
/// 10 % at rest, 15 % under the pointer, 30 % pressed, with no outline.
/// Disabled controls are at half strength, dimmed text at 55 %.
fn adwaita(name: &str, dark: bool, a: AdwaitaColors) -> Theme {
    let over = |t: f32| a.window.lerp(a.text, t);
    let dim = over(0.6);
    let disabled = over(0.5);
    let border = over(0.15);
    let button = |back: Color, text: Color| ButtonColors { back, border: back, text };
    let edit = |border: Color| EditColors { back: over(0.1), border, text: a.text };
    let plate = |t: f32| plated(a.text, a.header.lerp(a.text, t));
    Theme {
        name: name.into(),
        dark,
        window: WindowColors {
            back: a.window,
            text: a.text,
            text_disabled: dim,
            border,
            caption: Some(a.header),
            caption_text: None,
            client_back: a.card,
            separator: border,
        },
        button: States {
            normal: button(over(0.1), a.text),
            hover: Some(button(over(0.15), a.text)),
            pressed: Some(button(over(0.3), a.text)),
            disabled: Some(button(over(0.05), disabled)),
            focused: None,
        },
        edit: States {
            normal: edit(over(0.1)),
            hover: None,
            pressed: None,
            disabled: Some(EditColors { back: over(0.05), border: over(0.05), text: disabled }),
            focused: Some(edit(ADWAITA_BLUE)),
        },
        caption_button: States {
            // GNOME's buttons are circles on a 10 % plate. Full-height
            // buttons would run together into one block, so none at rest.
            normal: glyph(a.text),
            hover: Some(plate(0.15)),
            pressed: Some(plate(0.3)),
            disabled: Some(glyph(disabled)),
            focused: None,
        },
        icon: icons(a.text, a.text, disabled),
        overlay: OverlayColors { back: a.popover, text: a.text, border },
        accent: ADWAITA_BLUE,
        accent_system: true,
        accent_text: Color::WHITE,
        link: a.link,
        selection: ADWAITA_BLUE.with_alpha(if dark { 0x80 } else { 0x50 }),
        error: a.error,
        warning: a.warning,
        success: a.success,
        metrics: Metrics {
            button_radius: 9.0,
            window_radius: 15.0,
            overlay_radius: 15.0,
            spacing: 6.0,
            padding: 8.0,
            border_width: 1.0,
            icon_size: 16.0,
            control_height: 34.0,
            controls: ControlStyle::Adwaita,
        },
        fonts: Fonts {
            family: "Adwaita Sans".into(),
            fallbacks: vec!["Cantarell".into(), "Inter".into(), "Noto Sans".into()],
            size: 11.0,
        },
        backdrop: BackdropFills { window_alpha: 0.6, client_alpha: 0.7, ..BackdropFills::default() },
    }
}

/// Adwaita dark, from libadwaita's named colours.
pub fn adwaita_dark() -> Theme {
    let window = Color::rgb(0x22, 0x22, 0x26);
    let colors = AdwaitaColors {
        window,
        header: Color::rgb(0x2e, 0x2e, 0x32),
        card: window.lerp(Color::WHITE, 0.08),
        popover: Color::rgb(0x36, 0x36, 0x3a),
        text: Color::WHITE,
        link: Color::rgb(0x81, 0xd0, 0xff),
        error: Color::rgb(0xff, 0x93, 0x8c),
        warning: Color::rgb(0xff, 0xc2, 0x52),
        success: Color::rgb(0x78, 0xe9, 0xab),
    };
    adwaita("Adwaita Dark", true, colors)
}

/// Adwaita light, from libadwaita's named colours; the text is
/// `--window-fg-color` (80 % near-black) over the window.
pub fn adwaita_light() -> Theme {
    let window = Color::rgb(0xfa, 0xfa, 0xfb);
    let colors = AdwaitaColors {
        window,
        header: Color::WHITE,
        card: Color::WHITE,
        popover: Color::WHITE,
        text: window.lerp(Color::rgb(0x00, 0x00, 0x06), 0.8),
        link: Color::rgb(0x04, 0x61, 0xbe),
        error: Color::rgb(0xc3, 0x00, 0x00),
        warning: Color::rgb(0x90, 0x54, 0x00),
        success: Color::rgb(0x00, 0x7c, 0x3d),
    };
    adwaita("Adwaita Light", false, colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MIN_GLYPH_CONTRAST, MIN_TEXT_CONTRAST};

    #[test]
    fn every_preset_can_be_read() {
        for preset in Preset::ALL {
            for dark in [false, true] {
                let t = preset.theme(dark);
                let name = &t.name;
                assert_eq!(t.dark, dark);
                assert_eq!(t.window.back.is_dark(), dark, "{name}");
                assert!(t.accent_system, "{name}");
                let reads = |what: &str, text: Color, back: Color, min: f32| {
                    let ratio = text.contrast(back);
                    assert!(ratio >= min, "{name}: {what} {text} on {back} is {ratio:.2}:1");
                };
                let w = &t.window;
                reads("text", w.text, w.back, MIN_TEXT_CONTRAST);
                reads("pane text", w.text, w.client_back, MIN_TEXT_CONTRAST);
                reads("caption", w.caption_text.unwrap_or(w.text), w.caption.unwrap_or(w.back), MIN_TEXT_CONTRAST);
                reads("menu text", t.overlay.text, t.overlay.back, MIN_TEXT_CONTRAST);
                reads("edit text", t.edit.normal.text, t.edit.normal.back, MIN_TEXT_CONTRAST);
                for state in [WidgetState::Normal, WidgetState::Hover, WidgetState::Pressed] {
                    let b = t.button.get(state);
                    reads("button", b.text, b.back, MIN_GLYPH_CONTRAST);
                }
                reads("link", t.link, w.back, MIN_GLYPH_CONTRAST);
                reads("icon", t.icon.normal.main, w.back, MIN_GLYPH_CONTRAST);
                for (what, c) in [("error", t.error), ("warning", t.warning), ("success", t.success)] {
                    reads(what, c, w.back, MIN_GLYPH_CONTRAST);
                }
                reads("accent text", t.accent_text, t.accent, 2.4);
            }
        }
    }
}
