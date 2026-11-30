//! The XDG desktop portal's `org.freedesktop.appearance` settings.
//!
//! Every D-Bus call happens on a thread of its own: calling the portal can
//! start it, and a portal that hangs at login would otherwise hold up the
//! window for as long as D-Bus waits (25 seconds).

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pinus_egui_kit_theme::Color;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use super::{parse_portal_accent, parse_portal_scheme, FIRST_WAIT};

const NAMESPACE: &str = "org.freedesktop.appearance";
/// How old an answer may be before asking for it starts a new read.
const STALE: Duration = Duration::from_secs(1);

/// What the portal says, `None` for what it does not.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Settings {
    pub accent: Option<Color>,
    pub dark: Option<bool>,
}

struct State {
    settings: Settings,
    /// When the last read ended, whatever came of it.
    read: Option<Instant>,
    reading: bool,
    /// Somebody's wait for the first answer has run out.
    gave_up: bool,
}

static STATE: Mutex<State> =
    Mutex::new(State { settings: Settings { accent: None, dark: None }, read: None, reading: false, gave_up: false });
static READ: Condvar = Condvar::new();

type Handler = Box<dyn Fn() + Send>;
static HANDLERS: Mutex<Vec<Handler>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The last answer, starting a new read when it is old. Waits only for the
/// first one, and no longer than [`FIRST_WAIT`] in all.
pub fn current() -> Settings {
    let mut state = lock(&STATE);
    if !state.reading && state.read.is_none_or(|at| at.elapsed() >= STALE) {
        state.reading = start_read();
    }
    if state.read.is_none() && state.reading && !state.gave_up {
        let (s, timeout) =
            READ.wait_timeout_while(state, FIRST_WAIT, |s| s.read.is_none()).unwrap_or_else(|e| e.into_inner());
        state = s;
        if timeout.timed_out() && state.read.is_none() {
            state.gave_up = true;
            tracing::debug!("the desktop portal has not answered yet; going on without its appearance settings");
        }
    }
    state.settings
}

/// Start a thread that reads the settings once. Returns whether it runs.
fn start_read() -> bool {
    let spawned = std::thread::Builder::new().name("portal-appearance".into()).spawn(|| {
        let read = Connection::session().and_then(|conn| read_all(&settings_proxy(&conn)?));
        store(read.map_err(|e| tracing::debug!("desktop portal appearance: {e}")).ok());
    });
    spawned.map_err(|e| tracing::warn!("no thread to read the desktop portal: {e}")).is_ok()
}

/// Keep what a read found (the last answer, when it failed), and tell the
/// handlers when that is news to somebody.
fn store(read: Option<Settings>) {
    let changed = {
        let mut state = lock(&STATE);
        let first = state.read.is_none();
        let new = read.unwrap_or(state.settings);
        // A first answer somebody waited for and got is not a change.
        let changed = new != state.settings && (!first || state.gave_up);
        state.settings = new;
        state.read = Some(Instant::now());
        state.reading = false;
        READ.notify_all();
        changed
    };
    if changed {
        for handler in lock(&HANDLERS).iter() {
            handler();
        }
    }
}

/// See [`super::watch`].
pub fn watch(f: impl Fn() + Send + 'static) -> bool {
    let mut handlers = lock(&HANDLERS);
    if handlers.is_empty() {
        let spawned = std::thread::Builder::new().name("portal-watch".into()).spawn(|| {
            if let Err(e) = follow() {
                tracing::debug!("desktop portal changes are not followed: {e}");
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("no thread to watch the desktop portal: {e}");
            return false;
        }
    }
    handlers.push(Box::new(f));
    true
}

/// Read the settings again at each change, for as long as the bus lives.
fn follow() -> zbus::Result<()> {
    let conn = Connection::session()?;
    let proxy = settings_proxy(&conn)?;
    let changes = proxy.receive_signal_with_args("SettingChanged", &[(0, NAMESPACE)])?;
    // Subscribed first, so nothing between this read and the loop is lost.
    store(read_all(&proxy).ok());
    for _ in changes {
        store(read_all(&proxy).ok());
    }
    Ok(())
}

fn settings_proxy(conn: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(
        conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )
}

/// `ReadAll` is in every version of the interface, unlike `ReadOne`, and
/// wraps its values once, unlike `Read`.
fn read_all(proxy: &Proxy<'_>) -> zbus::Result<Settings> {
    let all: HashMap<String, HashMap<String, OwnedValue>> = proxy.call("ReadAll", &(&[NAMESPACE][..],))?;
    Ok(all.get(NAMESPACE).map(parse).unwrap_or_default())
}

fn parse(values: &HashMap<String, OwnedValue>) -> Settings {
    let accent = values.get("accent-color").and_then(|v| match &**v {
        Value::Structure(s) => match s.fields() {
            [Value::F64(r), Value::F64(g), Value::F64(b)] => parse_portal_accent((*r, *g, *b)),
            _ => None,
        },
        _ => None,
    });
    let dark = values.get("color-scheme").and_then(|v| match &**v {
        Value::U32(n) => parse_portal_scheme(*n),
        _ => None,
    });
    Settings { accent, dark }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(entries: Vec<(&str, Value<'_>)>) -> HashMap<String, OwnedValue> {
        entries.into_iter().map(|(k, v)| (k.to_owned(), OwnedValue::try_from(v).unwrap())).collect()
    }

    #[test]
    fn settings_are_read_by_type_and_the_rest_ignored() {
        let v = values(vec![
            ("accent-color", Value::from((1.0f64, 0.5f64, 0.0f64))),
            ("color-scheme", Value::from(1u32)),
            ("contrast", Value::from(0u32)),
        ]);
        assert_eq!(parse(&v), Settings { accent: Some(Color::rgb(255, 128, 0)), dark: Some(true) });
        // No preference, an older portal, and values of the wrong type.
        let v = values(vec![("accent-color", Value::from((-1.0f64, -1.0f64, -1.0f64))), ("color-scheme", 0u32.into())]);
        assert_eq!(parse(&v), Settings::default());
        assert_eq!(parse(&HashMap::new()), Settings::default());
        let v = values(vec![("accent-color", Value::from("red")), ("color-scheme", Value::from(1i32))]);
        assert_eq!(parse(&v), Settings::default());
    }

    #[test]
    fn a_missing_portal_is_waited_for_once() {
        let _ = current();
        let again = Instant::now();
        let _ = current();
        assert!(again.elapsed() < FIRST_WAIT, "the second call does not wait");
    }
}
