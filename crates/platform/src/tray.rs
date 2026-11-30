//! What a tray icon needs besides the icon: whether there can be one at
//! all, and telling a single click from a double one.
//!
//! The icon and its menu are the application's own (the `tray-icon` crate,
//! for one).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// Why there can be no AppIndicator tray icon here, or `None` when there
/// can be.
///
/// With `tray-icon`'s `libappindicator` backend (its default) the icon on
/// Linux needs a library that is opened at run time; when the system has
/// none, its loader panics on the tray thread. Asking first turns that into
/// one line in the log. Its `ksni` backend needs no library: do not ask
/// then. Windows and macOS always have a tray (the notification area, the
/// menu bar).
pub fn unavailable() -> Option<String> {
    imp::unavailable()
}

#[cfg(target_os = "linux")]
mod imp {
    /// The names `libappindicator-sys` tries, in its order.
    const NAMES: [&str; 4] = [
        "libayatana-appindicator3.so.1",
        "libappindicator3.so.1",
        "libayatana-appindicator3.so",
        "libappindicator3.so",
    ];

    pub fn unavailable() -> Option<String> {
        // SAFETY: these libraries' initialisers only register GObject types;
        // the handle is dropped at once and the indicator loads its own.
        let found = NAMES.iter().any(|name| unsafe { libloading::Library::new(*name) }.is_ok());
        (!found).then(|| {
            "no AppIndicator library (libayatana-appindicator3 or libappindicator3) on this system; install one \
             for the tray icon"
                .to_owned()
        })
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    pub fn unavailable() -> Option<String> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickKind {
    Single,
    Double,
    Middle,
}

/// Tells single, double and middle clicks on a tray icon apart.
///
/// The systems' own double-click events do not do: Windows sends the single
/// click first and macOS sends none. This counts the button releases
/// instead, on a small thread. A single click is held for the system's
/// double-click time only while a double click has something to do
/// ([`Clicks::wait_for_double`]); otherwise it goes straight through.
///
/// `M` is whatever the application wants to keep from the moment of the
/// click; a double click carries its first click's. The thread ends when
/// the last clone is dropped.
pub struct Clicks<M> {
    releases: Sender<Release<M>>,
    double: Arc<AtomicBool>,
}

impl<M> Clone for Clicks<M> {
    fn clone(&self) -> Self {
        Self { releases: self.releases.clone(), double: self.double.clone() }
    }
}

/// A button released over the icon.
enum Release<M> {
    Left(M),
    Middle(M),
}

impl<M: Send + 'static> Clicks<M> {
    /// Start the thread; `on_click` runs on it. At first a double click has
    /// nothing to do.
    pub fn spawn(on_click: impl FnMut(ClickKind, M) + Send + 'static) -> std::io::Result<Self> {
        let (releases, rx) = mpsc::channel();
        let double = Arc::new(AtomicBool::new(false));
        let waits = double.clone();
        std::thread::Builder::new()
            .name("tray-clicks".into())
            .stack_size(64 * 1024)
            .spawn(move || count(&rx, &waits, crate::window::double_click_time, on_click))?;
        Ok(Self { releases, double })
    }

    /// The left button was released over the icon.
    pub fn left(&self, mark: M) {
        let _ = self.releases.send(Release::Left(mark));
    }

    /// The middle button was released over the icon.
    pub fn middle(&self, mark: M) {
        let _ = self.releases.send(Release::Middle(mark));
    }

    /// Whether a double click does something, so that a single one waits
    /// it out.
    pub fn wait_for_double(&self, wait: bool) {
        self.double.store(wait, Ordering::Relaxed);
    }
}

fn count<M>(
    releases: &Receiver<Release<M>>,
    double: &AtomicBool,
    gap: impl Fn() -> Duration,
    mut on_click: impl FnMut(ClickKind, M),
) {
    while let Ok(first) = releases.recv() {
        let mark = match first {
            Release::Middle(m) => {
                on_click(ClickKind::Middle, m);
                continue;
            }
            Release::Left(m) => m,
        };
        if !double.load(Ordering::Relaxed) {
            on_click(ClickKind::Single, mark);
            continue;
        }
        match releases.recv_timeout(gap()) {
            Ok(Release::Left(_)) => on_click(ClickKind::Double, mark),
            Ok(Release::Middle(m)) => {
                on_click(ClickKind::Single, mark);
                on_click(ClickKind::Middle, m);
            }
            Err(RecvTimeoutError::Timeout) => on_click(ClickKind::Single, mark),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_macos_always_have_a_tray() {
        if cfg!(any(windows, target_os = "macos")) {
            assert_eq!(unavailable(), None);
        }
    }

    /// What `releases`, all sent at once, come to.
    fn counted(releases: Vec<Release<u8>>, double: bool, gap: Duration) -> Vec<(ClickKind, u8)> {
        let (tx, rx) = mpsc::channel();
        for r in releases {
            tx.send(r).unwrap();
        }
        let got = Arc::new(std::sync::Mutex::new(Vec::new()));
        let out = got.clone();
        let t = std::thread::spawn(move || {
            count(&rx, &AtomicBool::new(double), || gap, |kind, mark| out.lock().unwrap().push((kind, mark)));
        });
        // Time for a lone click to wait out the gap before the channel goes.
        std::thread::sleep(Duration::from_millis(150));
        drop(tx);
        t.join().unwrap();
        let got = got.lock().unwrap().clone();
        got
    }

    #[test]
    fn clicks_are_told_apart() {
        use ClickKind::*;
        use Release::{Left, Middle as Mid};
        let (short, long) = (Duration::from_millis(10), Duration::from_secs(20));
        // Nothing to wait for: each goes straight through.
        assert_eq!(counted(vec![Left(1), Left(2)], false, long), [(Single, 1), (Single, 2)]);
        assert_eq!(counted(vec![Left(1), Left(2)], true, long), [(Double, 1)], "with the first click's mark");
        assert_eq!(counted(vec![Left(1)], true, short), [(Single, 1)]);
        assert_eq!(counted(vec![Mid(1)], true, long), [(Middle, 1)]);
        assert_eq!(counted(vec![Left(1), Mid(2)], true, long), [(Single, 1), (Middle, 2)]);
    }

    #[test]
    fn a_click_reaches_the_callback() {
        let (tx, rx) = mpsc::channel();
        let clicks = Clicks::spawn(move |kind, mark: &str| tx.send((kind, mark)).unwrap()).unwrap();
        clicks.clone().left("here");
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok((ClickKind::Single, "here")));
        // The thread ends with the last handle, and the callback with it.
        drop(clicks);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Err(RecvTimeoutError::Disconnected));
    }
}
