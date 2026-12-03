//! One running copy per user, session and data folder, and a way for a
//! second launch to hand its request to that copy.
//!
//! The lock and the channel are local to the user's session. With `App` the
//! name in [`Id`] and `app` the same in lower case:
//!
//! - **Windows**: a named mutex `Local\App-<key>` (the `Local\` namespace
//!   is per logon session) and a named pipe `\\.\pipe\app-<session>-<key>`
//!   (pipe names are machine-wide, hence the session id) that rejects remote
//!   clients and, by the default pipe security, takes writes only from the
//!   same user, administrators and the system.
//! - **Linux and the BSDs**: `flock` on `app-<key>.lock` and a Unix socket
//!   `app-<key>.sock` (mode 0600) in `$XDG_RUNTIME_DIR`, which is the
//!   user's own and lives as long as the login.
//! - **macOS**: the same in `$TMPDIR`, a per-user folder.
//!
//! Where neither runtime folder exists, the cache folder holds both. `<key>`
//! is a hash of the user's name and the data folder, so copies with
//! different data folders (test setups) run side by side, and two users
//! sharing a portable folder do not meet. All of these names are stable: a
//! newer version finds an older one that is still running.
//!
//! What a launch hands over is the application's own [`Message`]. On the
//! wire it is a 4-byte little-endian length and the encoded message; the
//! primary answers `OK` when it can decode it.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What a later launch asks the running copy to do, in the application's
/// own encoding. Copies of different versions may talk to each other, so
/// start it with a version, and have `decode` refuse what it does not know:
/// the launch that sent it is then told that it was not understood.
pub trait Message: Sized + Send + 'static {
    /// The bytes to send: at least one, and at most 4 MiB.
    fn encode(&self) -> Vec<u8>;
    fn decode(body: &[u8]) -> Option<Self>;
}

/// Which copies of which application share one instance.
#[derive(Debug, Clone, Copy)]
pub struct Id<'a> {
    /// The application's name: ASCII letters, digits, `-` and `_`.
    pub app: &'a str,
    /// The folder with its data; another folder is another instance.
    pub data_dir: &'a Path,
    /// Holds the lock and the socket where the system has no runtime
    /// folder for the user.
    pub cache_dir: &'a Path,
}

/// The frame for a message: its length, then its body.
fn frame(message: &impl Message) -> std::io::Result<Vec<u8>> {
    let body = message.encode();
    // An empty frame is how the listener is woken to shut down.
    if body.is_empty() || body.len() > MAX_MESSAGE as usize {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("a message of {} bytes cannot be sent (1 to {MAX_MESSAGE})", body.len()),
        ));
    }
    let mut out = (body.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&body);
    Ok(out)
}

/// The largest message accepted: a request with some text, not a file.
const MAX_MESSAGE: u32 = 4 << 20;

/// Read one frame: its length, then its body.
fn read_frame(r: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if len > MAX_MESSAGE {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "message too large"));
    }
    let mut body = vec![0u8; len as usize];
    r.read_exact(&mut body)?;
    Ok(body)
}

/// The outcome of [`acquire`].
pub enum Instance<M> {
    /// This process is the one; keep the guard for as long as it runs.
    Primary(InstanceGuard<M>),
    /// Another copy holds the lock: hand over with [`send`] and leave.
    Secondary,
}

type Handler<M> = Box<dyn Fn(M) + Send>;

/// Messages received before a handler was set wait here.
struct Inbox<M> {
    handler: Option<Handler<M>>,
    waiting: Vec<M>,
}

impl<M> Inbox<M> {
    fn deliver(&mut self, m: M) {
        match &self.handler {
            Some(h) => h(m),
            None => self.waiting.push(m),
        }
    }
}

/// Held by the primary copy. Dropping it releases the lock and stops
/// listening, so a restarted copy can take over at once.
pub struct InstanceGuard<M> {
    inbox: Arc<Mutex<Inbox<M>>>,
    stop: Arc<AtomicBool>,
    listener: Option<std::thread::JoinHandle<()>>,
    imp: imp::Lock,
}

impl<M> InstanceGuard<M> {
    /// Call `f` for each message from a later launch, starting with those
    /// that arrived before this was set. `f` runs on the listener's thread.
    pub fn set_handler(&self, f: impl Fn(M) + Send + 'static) {
        let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
        for m in std::mem::take(&mut inbox.waiting) {
            f(m);
        }
        inbox.handler = Some(Box::new(f));
    }

    /// Whether later launches can reach this copy (the pipe or socket could
    /// be created).
    pub fn listening(&self) -> bool {
        self.listener.is_some()
    }
}

impl<M> Drop for InstanceGuard<M> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.listener.take() {
            // Wake the listener out of its blocking accept with a
            // connection of our own; it sees the flag and leaves.
            self.imp.wake_listener();
            let deadline = Instant::now() + Duration::from_secs(2);
            while !t.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            if t.is_finished() {
                let _ = t.join();
            }
        }
        self.imp.release();
    }
}

/// Take the single-instance lock for this user, session and data folder.
/// A primary starts listening for later launches straight away; messages
/// wait until [`InstanceGuard::set_handler`]. Where the platform offers no
/// lock at all, every launch is primary.
pub fn acquire<M: Message>(id: &Id) -> Instance<M> {
    let names = Names::new(id);
    match imp::Lock::acquire(&names) {
        None => Instance::Secondary,
        Some((lock, server)) => {
            let inbox = Arc::new(Mutex::new(Inbox { handler: None, waiting: Vec::new() }));
            let stop = Arc::new(AtomicBool::new(false));
            let listener = server.and_then(|server| {
                let (inbox, stop) = (inbox.clone(), stop.clone());
                std::thread::Builder::new()
                    .name(format!("{}-instance", names.file))
                    .spawn(move || {
                        imp::serve(server, &stop, &mut |m| inbox.lock().unwrap_or_else(|e| e.into_inner()).deliver(m))
                    })
                    .map_err(|e| tracing::warn!("single-instance listener not started: {e}"))
                    .ok()
            });
            Instance::Primary(InstanceGuard { inbox, stop, listener, imp: lock })
        }
    }
}

/// Whether a copy holds the lock, without taking it. On Unix the lock is tested by taking it for
/// an instant.
pub fn is_running(id: &Id) -> bool {
    imp::is_locked(&Names::new(id))
}

/// Hand `message` to the primary copy. Retries until
/// `timeout` while the primary is still starting; an error means no copy
/// answered.
pub fn send(id: &Id, message: &impl Message, timeout: Duration) -> std::io::Result<()> {
    let names = Names::new(id);
    let frame = frame(message)?;
    let deadline = Instant::now() + timeout;
    // The exchange runs on a thread of its own so that a primary that
    // accepted the connection and then hung cannot hang this launch.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let mut conn = loop {
                match imp::connect(&names) {
                    Ok(c) => break c,
                    Err(e) if Instant::now() >= deadline => return Err(e),
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            };
            conn.write_all(&frame)?;
            conn.flush()?;
            let mut ack = [0u8; 2];
            conn.read_exact(&mut ack)?;
            if &ack == b"OK" {
                Ok(())
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "unexpected answer"))
            }
        })();
        let _ = tx.send(result);
    });
    let wait = deadline.saturating_duration_since(Instant::now()) + Duration::from_secs(1);
    rx.recv_timeout(wait)
        .unwrap_or_else(|_| Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "the running copy did not answer")))
}

/// Handle one connection on the primary's side: read the frame, answer
/// `OK`, deliver it. An empty frame is the guard waking its own listener.
fn handle_connection<M: Message>(conn: &mut (impl Read + Write), deliver: &mut dyn FnMut(M)) {
    match read_frame(conn) {
        Ok(body) if body.is_empty() => {}
        Ok(body) => match M::decode(&body) {
            Some(m) => {
                let _ = conn.write_all(b"OK");
                let _ = conn.flush();
                tracing::info!("a later launch handed over");
                deliver(m);
            }
            None => tracing::warn!("single-instance channel: a message that does not parse"),
        },
        Err(e) => tracing::debug!("single-instance channel: {e}"),
    }
}

/// The names of the lock and the channel.
#[derive(Debug, Clone)]
struct Names {
    /// The application's name as given, in the Windows mutex (whose names
    /// are case-sensitive).
    #[cfg_attr(not(windows), allow(dead_code))]
    app: String,
    /// The same in lower case, in every other name.
    file: String,
    /// The hash naming everything: user and data folder.
    key: String,
    /// Where the Unix lock file and socket go.
    #[cfg_attr(windows, allow(dead_code))]
    dir: PathBuf,
}

impl Names {
    fn new(id: &Id) -> Names {
        let user = ["USERDOMAIN", "USERNAME", "USER", "LOGNAME"]
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .collect::<Vec<_>>()
            .join("\\");
        Names {
            app: id.app.to_owned(),
            file: id.app.to_ascii_lowercase(),
            key: instance_key(&user, id.data_dir),
            dir: runtime_dir(id.cache_dir),
        }
    }
}

/// The hash in every name: FNV-1a, stable across builds and versions (a
/// newer version must find an older one's lock), over the user and the data
/// folder (made absolute; on Windows, where paths ignore case, lower-cased).
fn instance_key(user: &str, data_dir: &Path) -> String {
    let dir = std::fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
    let mut dir = dir.to_string_lossy().into_owned();
    if cfg!(windows) {
        dir = dir.to_lowercase();
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in user.bytes().chain([0]).chain(dir.bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The per-user folder for the lock file and socket on Unix systems.
fn runtime_dir(cache_dir: &Path) -> PathBuf {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute() && p.is_dir());
    let found = if cfg!(target_os = "macos") { var("TMPDIR") } else { var("XDG_RUNTIME_DIR") };
    found.unwrap_or_else(|| cache_dir.to_path_buf())
}

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::os::windows::io::FromRawHandle;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

    use super::{handle_connection, Message, Names};

    pub struct Lock {
        mutex: HANDLE,
        pipe: String,
    }

    // SAFETY: a mutex handle is a kernel object reference, usable from any
    // thread; it is only closed once, in `release`.
    unsafe impl Send for Lock {}

    pub struct Server {
        pipe: String,
        /// The first instance, created while acquiring so a later launch can
        /// connect before the listener thread runs.
        first: HANDLE,
    }

    // SAFETY: as for `Lock`; the handle moves to the listener thread once.
    unsafe impl Send for Server {}

    fn pipe_name(names: &Names) -> String {
        let mut session = 0u32;
        // SAFETY: plain out-parameter call.
        let _ = unsafe { ProcessIdToSessionId(std::process::id(), &mut session) };
        format!(r"\\.\pipe\{}-{session}-{}", names.file, names.key)
    }

    fn create_pipe(name: &str, first: bool) -> Option<HANDLE> {
        let mode = if first { PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE } else { PIPE_ACCESS_DUPLEX };
        // SAFETY: the name outlives the call; default security (the owner,
        // administrators and SYSTEM may write).
        let h = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(name),
                mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                65536,
                0,
                None,
            )
        };
        (h != INVALID_HANDLE_VALUE && !h.is_invalid()).then_some(h)
    }

    impl Lock {
        pub fn acquire(names: &Names) -> Option<(Lock, Option<Server>)> {
            let name = HSTRING::from(format!(r"Local\{}-{}", names.app, names.key));
            // SAFETY: the name outlives the call; the handle is closed in
            // `release` (or right here for a secondary).
            let mutex = match unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) } {
                Ok(h) => h,
                Err(e) => {
                    tracing::warn!("single-instance mutex: {e}; running without the lock");
                    return Some((Lock { mutex: HANDLE::default(), pipe: String::new() }, None));
                }
            };
            // SAFETY: read right after the call that set it.
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                // SAFETY: our own handle, closed once.
                unsafe {
                    let _ = CloseHandle(mutex);
                }
                return None;
            }
            let pipe = pipe_name(names);
            // A restarting copy may still be closing its pipe: try for a
            // moment before going without.
            let mut first = None;
            for _ in 0..20 {
                first = create_pipe(&pipe, true);
                if first.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            if first.is_none() {
                tracing::warn!(
                    "single-instance pipe {pipe} could not be created; later launches cannot reach this copy"
                );
            }
            let server = first.map(|first| Server { pipe: pipe.clone(), first });
            Some((Lock { mutex, pipe }, server))
        }

        pub fn wake_listener(&self) {
            // Between two clients the listener briefly has no pipe instance
            // to connect to; try again for a moment.
            for _ in 0..10 {
                if let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open(&self.pipe) {
                    use std::io::Write;
                    let _ = f.write_all(&0u32.to_le_bytes());
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        pub fn release(&mut self) {
            if !self.mutex.is_invalid() {
                // SAFETY: our own handle, closed once.
                unsafe {
                    let _ = CloseHandle(self.mutex);
                }
                self.mutex = HANDLE::default();
            }
        }
    }

    pub fn serve<M: Message>(server: Server, stop: &AtomicBool, deliver: &mut dyn FnMut(M)) {
        let mut next = Some(server.first);
        while !stop.load(Ordering::SeqCst) {
            let Some(h) = next.take().or_else(|| create_pipe(&server.pipe, false)) else {
                tracing::warn!("single-instance pipe lost; later launches cannot reach this copy");
                return;
            };
            // SAFETY: a valid pipe handle; blocking connect.
            let connected = unsafe { ConnectNamedPipe(h, None) }.is_ok()
                // SAFETY: read right after the call that set it.
                || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
            // SAFETY: the handle is ours; the File owns and closes it.
            let mut file = unsafe { File::from_raw_handle(h.0) };
            if connected && !stop.load(Ordering::SeqCst) {
                handle_connection(&mut file, deliver);
                // Disconnecting throws away what the client has not read
                // yet, the `OK` included: a sender that read it late saw a
                // broken pipe, took the hand-over for failed and tried
                // again, and the message arrived twice. Flushing a pipe
                // waits until the client has read everything (or closed
                // its end); `File::flush` does nothing on Windows.
                // SAFETY: still the pipe handle owned by `file`.
                unsafe {
                    let _ = FlushFileBuffers(h);
                    let _ = DisconnectNamedPipe(h);
                }
            }
            drop(file);
        }
    }

    pub fn connect(names: &Names) -> std::io::Result<File> {
        std::fs::OpenOptions::new().read(true).write(true).open(pipe_name(names))
    }

    pub fn is_locked(names: &Names) -> bool {
        let name = HSTRING::from(format!(r"Local\{}-{}", names.app, names.key));
        // SAFETY: the name outlives the call; the handle is closed at once.
        match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(name.as_ptr())) } {
            Ok(h) => {
                // SAFETY: our own handle, closed once.
                unsafe {
                    let _ = CloseHandle(h);
                }
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(unix)]
mod imp {
    use std::fs::File;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::{handle_connection, Message, Names};

    pub struct Lock {
        file: Option<File>,
        socket: PathBuf,
        listening: bool,
    }

    pub type Server = UnixListener;

    fn paths(names: &Names) -> (PathBuf, PathBuf) {
        let base = format!("{}-{}", names.file, names.key);
        (names.dir.join(format!("{base}.lock")), names.dir.join(format!("{base}.sock")))
    }

    impl Lock {
        pub fn acquire(names: &Names) -> Option<(Lock, Option<Server>)> {
            let (lock_path, socket) = paths(names);
            let _ = std::fs::create_dir_all(&names.dir);
            let file = match std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock_path) {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("single-instance lock {}: {e}; running without it", lock_path.display());
                    let lock = Lock { file: None, socket, listening: false };
                    return Some((lock, None));
                }
            };
            match file.try_lock() {
                Ok(()) => {}
                Err(std::fs::TryLockError::WouldBlock) => return None,
                Err(std::fs::TryLockError::Error(e)) => {
                    tracing::warn!("single-instance lock {}: {e}; running without it", lock_path.display());
                    let lock = Lock { file: None, socket, listening: false };
                    return Some((lock, None));
                }
            }
            // Holding the lock, any socket file left is from a copy that
            // crashed.
            let _ = std::fs::remove_file(&socket);
            let server = match UnixListener::bind(&socket) {
                Ok(l) => {
                    let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600));
                    Some(l)
                }
                Err(e) => {
                    tracing::warn!(
                        "single-instance socket {}: {e}; later launches cannot reach this copy",
                        socket.display()
                    );
                    None
                }
            };
            let listening = server.is_some();
            Some((Lock { file: Some(file), socket, listening }, server))
        }

        pub fn wake_listener(&self) {
            if let Ok(mut s) = UnixStream::connect(&self.socket) {
                use std::io::Write;
                let _ = s.write_all(&0u32.to_le_bytes());
            }
        }

        pub fn release(&mut self) {
            if self.listening {
                let _ = std::fs::remove_file(&self.socket);
            }
            // Closing the file drops the lock; the file itself stays, so
            // another copy never locks a file that is being deleted.
            self.file = None;
        }
    }

    pub fn serve<M: Message>(server: Server, stop: &AtomicBool, deliver: &mut dyn FnMut(M)) {
        for conn in server.incoming() {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            let Ok(mut conn) = conn else { continue };
            let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
            let _ = conn.set_write_timeout(Some(Duration::from_secs(2)));
            handle_connection(&mut conn, deliver);
        }
    }

    pub fn connect(names: &Names) -> std::io::Result<UnixStream> {
        let s = UnixStream::connect(paths(names).1)?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.set_write_timeout(Some(Duration::from_secs(3)))?;
        Ok(s)
    }

    pub fn is_locked(names: &Names) -> bool {
        let Ok(file) = std::fs::OpenOptions::new().write(true).open(paths(names).0) else { return false };
        matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock))
    }
}

#[cfg(not(any(windows, unix)))]
mod imp {
    use std::sync::atomic::AtomicBool;

    use super::{Message, Names};

    pub struct Lock;
    pub struct Server;

    impl Lock {
        pub fn acquire(_: &Names) -> Option<(Lock, Option<Server>)> {
            Some((Lock, None))
        }
        pub fn wake_listener(&self) {}
        pub fn release(&mut self) {}
    }

    pub fn serve<M: Message>(_: Server, _: &AtomicBool, _: &mut dyn FnMut(M)) {}

    pub fn is_locked(_: &Names) -> bool {
        false
    }

    pub fn connect(_: &Names) -> std::io::Result<std::io::Cursor<Vec<u8>>> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no single-instance channel on this platform"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A versioned text message.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Text(String);

    impl Message for Text {
        fn encode(&self) -> Vec<u8> {
            format!("v1\n{}", self.0).into_bytes()
        }

        fn decode(body: &[u8]) -> Option<Text> {
            std::str::from_utf8(body).ok()?.strip_prefix("v1\n").map(|t| Text(t.to_owned()))
        }
    }

    /// A message as it would come from a version this one cannot read.
    struct Raw(Vec<u8>);

    impl Message for Raw {
        fn encode(&self) -> Vec<u8> {
            self.0.clone()
        }

        fn decode(_: &[u8]) -> Option<Raw> {
            None
        }
    }

    fn text(s: &str) -> Text {
        Text(s.to_owned())
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pinus-egui-kit-instance-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn id(dir: &Path) -> Id<'_> {
        Id { app: "KitTest", data_dir: dir, cache_dir: dir }
    }

    /// One end of a connection: what the other side sent, and what this
    /// side writes back.
    struct Conn {
        input: std::io::Cursor<Vec<u8>>,
        output: Vec<u8>,
    }

    impl Read for Conn {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(buf)
        }
    }

    impl Write for Conn {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.output.write(buf)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn served(input: Vec<u8>) -> (Vec<Text>, Vec<u8>) {
        let mut conn = Conn { input: std::io::Cursor::new(input), output: Vec::new() };
        let mut got = Vec::new();
        handle_connection(&mut conn, &mut |m| got.push(m));
        (got, conn.output)
    }

    #[test]
    fn a_good_message_is_acknowledged_and_delivered() {
        let m = text("two\nlines, ключ");
        let sent = frame(&m).unwrap();
        assert_eq!(u32::from_le_bytes(sent[..4].try_into().unwrap()) as usize, sent.len() - 4, "length prefix");
        let (got, reply) = served(sent);
        assert_eq!(got, vec![m]);
        assert_eq!(reply, b"OK", "the sender waits for this before it exits");
    }

    #[test]
    fn bad_or_empty_frames_are_neither_acknowledged_nor_delivered() {
        // An empty frame is how the listener is woken to shut down.
        let (got, reply) = served(0u32.to_le_bytes().to_vec());
        assert!(got.is_empty() && reply.is_empty());
        // A newer build's message an older one cannot act on.
        let (got, reply) = served(frame(&Raw(b"v2\nfuture".to_vec())).unwrap());
        assert!(got.is_empty() && reply.is_empty());
        // A frame cut short.
        let mut cut = frame(&text("hi")).unwrap();
        cut.truncate(cut.len() - 1);
        let (got, reply) = served(cut);
        assert!(got.is_empty() && reply.is_empty());
    }

    #[test]
    fn what_cannot_be_sent_is_an_error() {
        assert!(frame(&Raw(Vec::new())).is_err(), "it would wake the listener instead");
        assert!(frame(&Raw(vec![0; MAX_MESSAGE as usize + 1])).is_err());
        assert!(frame(&Raw(vec![0; MAX_MESSAGE as usize])).is_ok());
    }

    #[test]
    fn frames_up_to_the_limit_are_read_and_short_reads_fail() {
        let mut exact = MAX_MESSAGE.to_le_bytes().to_vec();
        exact.extend(std::iter::repeat_n(b'x', MAX_MESSAGE as usize));
        assert_eq!(read_frame(&mut exact.as_slice()).unwrap().len(), MAX_MESSAGE as usize);
        assert!(read_frame(&mut (MAX_MESSAGE + 1).to_le_bytes().as_slice()).is_err());
        assert!(read_frame(&mut [1u8, 0].as_slice()).is_err(), "a cut length");
        let mut short = 10u32.to_le_bytes().to_vec();
        short.extend_from_slice(b"abc");
        assert!(read_frame(&mut short.as_slice()).is_err(), "a cut body");
    }

    /// A sender that reads the answer late (a busy machine) still gets it,
    /// and the message arrives once.
    #[test]
    fn an_answer_read_late_is_not_lost() {
        let wait = Duration::from_secs(5);
        let dir = temp_dir("late-reader");
        let Instance::Primary(guard) = acquire::<Text>(&id(&dir)) else { panic!("the first is primary") };
        let (tx, rx) = std::sync::mpsc::channel();
        guard.set_handler(move |m| {
            let _ = tx.send(m);
        });
        for round in 0..3 {
            let mut conn = imp::connect(&Names::new(&id(&dir))).unwrap();
            conn.write_all(&frame(&text("late")).unwrap()).unwrap();
            conn.flush().unwrap();
            assert_eq!(rx.recv_timeout(wait).unwrap(), text("late"), "round {round}");
            // The primary has answered and moved on by now.
            std::thread::sleep(Duration::from_millis(300));
            let mut ack = [0u8; 2];
            conn.read_exact(&mut ack).unwrap_or_else(|e| panic!("round {round}: the answer was lost: {e}"));
            assert_eq!(&ack, b"OK");
        }
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "each message arrives once");
        drop(guard);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn keys_differ_by_data_folder_and_user_and_are_stable() {
        let a = instance_key("me", Path::new("/data/one"));
        assert_eq!(a, instance_key("me", Path::new("/data/one")));
        assert_ne!(a, instance_key("me", Path::new("/data/two")));
        assert_ne!(a, instance_key("you", Path::new("/data/one")));
        assert_eq!(a.len(), 16);
        // FNV-1a must not change between versions: a newer copy has to
        // find an older one.
        assert_eq!(instance_key("", Path::new("")), "af63bd4c8601b7df");
    }

    #[test]
    fn a_second_launch_hands_over_and_a_different_home_does_not() {
        let wait = Duration::from_secs(5);
        let dir = temp_dir("handover");
        let Instance::Primary(guard) = acquire::<Text>(&id(&dir)) else { panic!("the first is primary") };
        assert!(guard.listening());
        // Sent before the handler exists: kept for it.
        send(&id(&dir), &text("early"), wait).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        guard.set_handler(move |m| {
            let _ = tx.send(m);
        });
        assert_eq!(rx.recv_timeout(wait).unwrap(), text("early"));

        assert!(matches!(acquire::<Text>(&id(&dir)), Instance::Secondary), "the same home is taken");
        assert!(is_running(&id(&dir)));
        send(&id(&dir), &text("late"), wait).unwrap();
        assert_eq!(rx.recv_timeout(wait).unwrap(), text("late"));
        // Not understood: the sender hears of it, and the channel lives on.
        assert!(send(&id(&dir), &Raw(b"v2\nfuture".to_vec()), wait).is_err());
        send(&id(&dir), &text("after"), wait).unwrap();
        assert_eq!(rx.recv_timeout(wait).unwrap(), text("after"));

        let other = temp_dir("handover-other");
        let Instance::Primary(other_guard) = acquire::<Text>(&id(&other)) else {
            panic!("another home is its own instance")
        };
        drop(other_guard);
        let another_app = Id { app: "KitTestTwo", ..id(&dir) };
        assert!(matches!(acquire::<Text>(&another_app), Instance::Primary(_)), "another app is its own instance");

        // Released: the next launch is primary again, and nobody answers
        // on the old channel.
        drop(guard);
        assert!(send(&id(&dir), &text("gone"), Duration::from_millis(200)).is_err());
        assert!(!is_running(&id(&dir)));
        let Instance::Primary(again) = acquire::<Text>(&id(&dir)) else { panic!("the lock was released") };
        assert!(again.listening());
        drop(again);
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&other).ok();
    }
}
