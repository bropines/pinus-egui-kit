//! What a window looks like, as plain data: colours, the system accent's
//! shades, the backdrop kinds, and complete themes modelled on Fluent 2
//! (Windows 11), macOS, KDE's Breeze and GNOME's Adwaita.
//!
//! No toolkit and no system calls, so a headless program can link it:
//! `pinus-egui-kit-platform` reads the system's accent and applies
//! backdrops, and `pinus-egui-kit` turns a [`Theme`] into egui's style.

mod backdrop;
mod color;
pub mod presets;
mod theme;

pub use backdrop::{backdrop_fill, Backdrop};
pub use color::{Color, ColorParseError};
pub use presets::Preset;
pub use theme::{
    BackdropFills, ButtonColors, ControlStyle, EditColors, Fonts, GlyphColors, Metrics, OverlayColors, States, Surface,
    SystemAccent, Theme, WidgetState, WindowColors, WINDOWS_BLUE,
};

/// Text must reach WCAG AA against what it sits on.
pub const MIN_TEXT_CONTRAST: f32 = 4.5;
/// Icons, caption glyphs, links and text on the accent: WCAG's 3:1 for
/// graphics and large text.
pub const MIN_GLYPH_CONTRAST: f32 = 3.0;
