//! This program's windows on Windows (Win32).

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
};

struct TitleSearch {
    pid: u32,
    title: Vec<u16>,
    found: Option<isize>,
}

unsafe extern "system" fn visit_title(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `TitleSearch` passed by
    // `own_window_by_title`, alive for the whole enumeration.
    let search = unsafe { &mut *(lparam.0 as *mut TitleSearch) };
    let mut pid = 0u32;
    // SAFETY: EnumWindows hands us valid top-level window handles.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != search.pid {
        return BOOL(1);
    }
    // SAFETY: as above; the buffer is sized from the reported length.
    let len = unsafe { GetWindowTextLengthW(hwnd) }.max(0) as usize;
    if len != search.title.len() {
        return BOOL(1);
    }
    let mut buf = vec![0u16; len + 1];
    // SAFETY: as above.
    let got = unsafe { GetWindowTextW(hwnd, &mut buf) }.max(0) as usize;
    if got == len && buf[..got] == search.title[..] {
        search.found = Some(hwnd.0 as isize);
        return BOOL(0);
    }
    BOOL(1)
}

pub fn own_window_by_title(title: &str) -> Option<isize> {
    let mut search = TitleSearch {
        // SAFETY: no preconditions.
        pid: unsafe { GetCurrentProcessId() },
        title: title.encode_utf16().collect(),
        found: None,
    };
    // SAFETY: `visit_title` only uses `search` through the pointer while
    // EnumWindows runs; it stops early (an "error" result) once found.
    let _ = unsafe { EnumWindows(Some(visit_title), LPARAM(&mut search as *mut TitleSearch as isize)) };
    search.found
}

pub fn double_click_time() -> std::time::Duration {
    // SAFETY: no preconditions.
    let ms = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
    std::time::Duration::from_millis(u64::from(ms.clamp(100, 5000)))
}
