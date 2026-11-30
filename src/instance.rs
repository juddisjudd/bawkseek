use std::ptr;
use std::sync::OnceLock;

use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

use crate::config;
use crate::updater::RELAUNCH_FLAG;

static WAKE: OnceLock<usize> = OnceLock::new();

/// Returns false when another copy already runs on this data folder, after asking it to show its window.
pub fn claim() -> bool {
    let name: Vec<u16> = event_name().encode_utf16().chain([0]).collect();
    // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call.
    let event = unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) };
    if event.is_null() {
        return true;
    }
    // An update starts the new version before the old one quits, so the new one must not defer to it.
    let relaunched = std::env::args().any(|arg| arg == RELAUNCH_FLAG);
    // SAFETY: `event` is a valid handle this process owns.
    unsafe {
        if GetLastError() == ERROR_ALREADY_EXISTS && !relaunched {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(event);
            CloseHandle(event);
            return false;
        }
    }
    let _ = WAKE.set(event as usize);
    true
}

/// Calls `wake` on a background thread each time another copy starts.
pub fn on_wake(wake: impl Fn() + Send + 'static) {
    let Some(&event) = WAKE.get() else {
        return;
    };
    std::thread::spawn(move || {
        // SAFETY: the handle stays open until the process exits.
        while unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
            wake();
        }
    });
}

/// One copy per data folder, since `BAWKSEEK_HOME` is how a second copy runs on purpose.
fn event_name() -> String {
    let dir = config::data_dir().unwrap_or_default();
    let digest = Sha256::digest(dir.to_string_lossy().to_lowercase().as_bytes());
    let id: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("Local\\bawkseek-{id}")
}
