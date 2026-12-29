//! Keeps the widget directly above the desktop: behind every other window, but
//! still in view when Win+D lifts the desktop over them.

use std::{
    ptr,
    sync::atomic::{AtomicIsize, Ordering},
    thread,
    time::Duration,
};

use tauri::WebviewWindow;
use windows_sys::{
    Win32::{
        Foundation::HWND,
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook},
            WindowsAndMessaging::{
                EVENT_SYSTEM_FOREGROUND, FindWindowW, GW_HWNDPREV, GWL_EXSTYLE, GetWindow,
                GetWindowLongPtrW, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
                WINEVENT_OUTOFCONTEXT, WS_EX_TOPMOST,
            },
        },
    },
    w,
};

/// Windows reports a new foreground window before it has finished reordering the
/// rest, so look again after each of these.
const LOOK_AGAIN: [Duration; 3] = [
    Duration::from_millis(50),
    Duration::from_millis(150),
    Duration::from_millis(400),
];

/// Windows gives the callback no way to carry this.
static WIDGET: AtomicIsize = AtomicIsize::new(0);

/// Must be called on the main thread, whose event loop delivers the callbacks.
pub fn stay_on(window: &WebviewWindow) -> tauri::Result<()> {
    WIDGET.store(window.hwnd()?.0 as isize, Ordering::Relaxed);
    settle();
    // Win+D, clicking the widget and switching windows all change the foreground.
    // SAFETY: the callback is a plain function, so it outlives the hook.
    unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            ptr::null_mut(),
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
    }
    Ok(())
}

unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    settle();
    thread::spawn(|| {
        for wait in LOOK_AGAIN {
            thread::sleep(wait);
            settle();
        }
    });
}

fn settle() {
    let widget = WIDGET.load(Ordering::Relaxed) as HWND;
    // SAFETY: these calls fail harmlessly if a window has just gone.
    unsafe {
        // Looked up each time, as restarting Explorer makes a new one.
        let desktop = FindWindowW(w!("Progman"), ptr::null());
        if desktop.is_null() {
            return;
        }
        let above = GetWindow(desktop, GW_HWNDPREV);
        if above == widget {
            return;
        }
        // Going right behind an always-on-top window would make the widget one too.
        let on_top = GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
        let behind = if on_top { HWND_TOP } else { above };
        SetWindowPos(
            widget,
            behind,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
