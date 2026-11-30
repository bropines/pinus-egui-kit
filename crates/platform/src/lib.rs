//! The desktop around an application's windows, without a GUI toolkit.
//!
//! Everything here compiles on Windows, macOS and Linux (and the BSDs, which
//! build the Linux code). What a system cannot do returns an error, `None`
//! or `false`; nothing panics.
//!
//! | | Windows | macOS | X11 | Wayland |
//! |---|---|---|---|---|
//! | Accent ([`appearance`]) | registry, all seven shades | `NSColor` | desktop portal | desktop portal |
//! | Dark mode ([`appearance`]) | registry | `AppleInterfaceStyle` | desktop portal, else `gsettings` | the same |
//! | Menu theme ([`appearance`]) | yes | follows the system | follows the system | follows the system |
//! | Backdrops ([`backdrop`]) | Mica, Acrylic, blur | `NSVisualEffectView` | KWin's blur-behind | none |
//! | Window frame ([`backdrop`], [`window`]) | rounded corners, border, Snap Layouts | rounded corners | none | none |
//! | Single instance ([`instance`]) | named mutex and pipe | `flock` and a Unix socket | the same | the same |
//! | Autostart ([`autostart`]) | `HKCU\…\Run` | LaunchAgent | XDG autostart | XDG autostart |
//! | Installed fonts ([`fonts`]) | font folders, registry | font folders | `fc-list` | `fc-list` |
//! | Tray available ([`tray`]) | always | always | with an AppIndicator library | the same |
//!
//! AppKit objects (backdrops, windows) are touched only on the main thread;
//! elsewhere those calls do nothing and say so. [`fonts::installed`] and
//! [`autostart::login_item_status`] take a while and belong on a worker.

pub mod appearance;
pub mod autostart;
pub mod backdrop;
pub mod fonts;
pub mod instance;
pub mod tray;
pub mod window;

pub use pinus_egui_kit_theme as theme;

/// What went wrong.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The system refused, or cannot do this.
    #[error("{0}")]
    Platform(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn platform_err(msg: impl Into<String>) -> Error {
    Error::Platform(msg.into())
}
