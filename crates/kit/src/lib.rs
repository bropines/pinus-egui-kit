//! Make an egui desktop application look at home on Windows, macOS, KDE
//! and GNOME.
//!
//! - [`theme`]: themes as plain data, with presets for the four desktops.
//! - [`platform`]: the system's accent and dark mode, window backdrops,
//!   single instance, autostart, fonts, tray support.
//! - [`style`]: a theme applied to egui.
//! - [`chrome`]: a title bar and frame for undecorated windows.
//!
//! ```no_run
//! use pinus_egui_kit::{platform::appearance, style};
//!
//! # fn start(ctx: &egui::Context) {
//! let dark = appearance::system_prefers_dark().unwrap_or(true);
//! let mut theme = appearance::native_preset().theme(dark);
//! theme.resolve_system_accent(appearance::system_accent().as_ref());
//! style::apply(ctx, &theme, &style::Options::default());
//! # }
//! ```
//!
//! egui draws every widget itself, so this is a likeness, not native
//! widgets. The repository also carries eframe with fixes that tray
//! applications, backdrops and screenshots need; see `third_party/README.md`
//! there for what they are and how to use it.

pub mod chrome;
pub mod style;

pub use pinus_egui_kit_platform as platform;
pub use pinus_egui_kit_theme as theme;
