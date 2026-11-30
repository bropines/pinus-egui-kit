//! This program's own windows: finding them, and the frame details a
//! toolkit leaves out.

/// macOS: whether the application shows in the Dock and the Cmd+Tab switcher. A
/// menu-bar app (`LSUIElement`) is hidden there, which suits it while only
/// the menu-bar icon and the popup are up, but a settings or main window
/// should be reachable with Cmd+Tab like any other. Must be called on the
/// main thread (the GUI's); elsewhere and on other systems it does nothing.
pub fn set_in_app_switcher(shown: bool) {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
        let Some(mtm) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(mtm);
        let policy =
            if shown { NSApplicationActivationPolicy::Regular } else { NSApplicationActivationPolicy::Accessory };
        app.setActivationPolicy(policy);
        if shown {
            // Becoming a regular app does not bring it forward by itself.
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = shown;
}

/// One of this program's windows by its exact title, visible or not: a
/// Win32 `HWND` on Windows, a pointer to the `NSWindow` on macOS (for
/// [`crate::backdrop::apply_hwnd_with`]). For the windows egui creates
/// (immediate viewports), whose handles it does not hand out. `None`
/// elsewhere. Call it on the GUI's thread.
pub fn own_window_by_title(title: &str) -> Option<isize> {
    #[cfg(windows)]
    {
        win::own_window_by_title(title)
    }
    #[cfg(target_os = "macos")]
    {
        mac::own_window_by_title(title)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = title;
        None
    }
}

/// A maximise button the system tracks for a title bar the application draws
/// itself /// (see [`snap_layouts`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MaximizeButton {
    pub hovered: bool,
    pub pressed: bool,
}

/// Tell the system where the maximise button of this program's window
/// `title` is, for a title bar the application draws (`button`: x, y, width,
/// height in the window's client-area pixels; `None` when it has none now).
/// On Windows 11 resting the pointer on it then offers Snap Layouts. The
/// system takes over the button's pointer handling, so its hover and press
/// come back from here, and a click maximises or restores the window by
/// itself. `None` where this is not done (off Windows, or no such window):
/// the button is then an ordinary one. Call it every frame from the GUI's
/// thread.
pub fn snap_layouts(title: &str, button: Option<(i32, i32, i32, i32)>) -> Option<MaximizeButton> {
    #[cfg(windows)]
    {
        snap::snap_layouts(title, button)
    }
    #[cfg(not(windows))]
    {
        let _ = (title, button);
        None
    }
}

/// Whether [`round_corners`] does anything here (macOS): callers skip
/// finding the window otherwise.
pub const CAN_ROUND_CORNERS: bool = cfg!(target_os = "macos");

/// Round a borderless window's corners by `radius` points, given the
/// pointer [`own_window_by_title`] found: on macOS, where nothing rounds
/// them (on Windows 11 `backdrop::style_frame` asks the system to). Returns
/// whether it was done; elsewhere it does nothing. Call it on the GUI's
/// thread.
pub fn round_corners(window: isize, radius: f32) -> bool {
    #[cfg(target_os = "macos")]
    {
        mac::round_corners(window, radius)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, radius);
        false
    }
}

/// The longest gap between the two clicks of a double click, as the user
/// set it in the system (500 ms on Windows by default; macOS lets the
/// accessibility settings stretch it). 400 ms where the system will not tell.
pub fn double_click_time() -> std::time::Duration {
    #[cfg(windows)]
    {
        win::double_click_time()
    }
    #[cfg(target_os = "macos")]
    {
        let secs = objc2_app_kit::NSEvent::doubleClickInterval();
        if secs.is_finite() && secs > 0.05 {
            return std::time::Duration::from_secs_f64(secs.min(5.0));
        }
        std::time::Duration::from_millis(400)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::time::Duration::from_millis(400)
    }
}

#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod snap;
#[cfg(windows)]
mod win;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_found_where_there_is_no_window() {
        assert_eq!(own_window_by_title("pinus-egui-kit: no such window"), None);
        assert_eq!(snap_layouts("pinus-egui-kit: no such window", Some((0, 0, 46, 32))), None);
        assert!(!round_corners(0, 8.0));
    }

    #[test]
    fn the_double_click_time_is_sane() {
        let t = double_click_time();
        assert!((std::time::Duration::from_millis(50)..=std::time::Duration::from_secs(5)).contains(&t), "{t:?}");
    }
}
