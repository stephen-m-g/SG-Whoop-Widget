//! What lets all of my widgets act as one. The same file is in each of them.
//!
//! One hotkey opens every widget that's running, or closes them if all are open.
//! They also close together, once you go to a window that isn't one of them.
//!
//! Windows gives a hotkey to one program only, so whichever widget gets it first
//! tells the rest. If that one quits, another takes over. They find each other by
//! the class of a hidden window that each of them has.

use std::{ffi::c_void, sync::OnceLock, thread, time::Duration};

use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{
                MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, VK_A, VK_D,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW,
                FindWindowExW, GetForegroundWindow, GetMessageW, GetPropW,
                GetWindowThreadProcessId, HWND_MESSAGE, IsWindowVisible, KillTimer, MSG,
                PostMessageW, RegisterClassW, SetPropW, SetTimer, WINDOW_EX_STYLE, WINDOW_STYLE,
                WM_APP, WM_HOTKEY, WM_TIMER, WNDCLASSW,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

/// Alt+Shift+A. Development builds are a group of their own, on Alt+Shift+D.
const KEY: u32 = if cfg!(debug_assertions) {
    VK_D.0 as u32
} else {
    VK_A.0 as u32
};
const CLASS: PCWSTR = if cfg!(debug_assertions) {
    w!("StephenWidgetDev")
} else {
    w!("StephenWidget")
};

/// Kept on the hidden window: the widget's real one, and if it's used by keyboard.
const PANEL: PCWSTR = w!("panel");
const TYPED: PCWSTR = w!("typed");

const ASK: u32 = WM_APP + 1;
const CLOSE: usize = 0;
const OPEN: usize = 1;
const OPEN_IN_FRONT: usize = 2;

const HOTKEY_ID: i32 = 1;
const TIMER_ID: usize = 1;
/// How often to see if the hotkey has become free.
const RETRY_MS: u32 = 2000;

pub enum Ask {
    /// Only one widget can be in front, which is what gets the keyboard.
    Open {
        in_front: bool,
    },
    Close,
}

static ANSWER: OnceLock<Box<dyn Fn(Ask) + Send + Sync>> = OnceLock::new();

/// Joins the other widgets. `panel` is the handle of this one's window, and
/// `typed` says that it's used by keyboard, so it should be the one in front.
pub fn join(panel: *mut c_void, typed: bool, answer: impl Fn(Ask) + Send + Sync + 'static) {
    if ANSWER.set(Box::new(answer)).is_err() {
        return;
    }
    let panel = panel as isize;
    thread::spawn(move || {
        if let Err(error) = listen(panel, typed) {
            eprintln!("could not join the other widgets: {error}");
        }
    });
}

/// Makes the hidden window and answers its messages.
fn listen(panel: isize, typed: bool) -> Result<()> {
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            lpszClassName: CLASS,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        let panel = HANDLE(panel as *mut c_void);
        SetPropW(window, PANEL, Some(panel))?;
        if typed {
            SetPropW(window, TYPED, Some(panel))?; // Only its presence matters.
        }
        if !claim_hotkey(window) {
            SetTimer(Some(window), TIMER_ID, RETRY_MS, None);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

fn claim_hotkey(window: HWND) -> bool {
    let modifiers = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
    unsafe { RegisterHotKey(Some(window), HOTKEY_ID, modifiers, KEY) }.is_ok()
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    what: WPARAM,
    more: LPARAM,
) -> LRESULT {
    match message {
        WM_HOTKEY => toggle_all(),
        WM_TIMER => {
            if claim_hotkey(window) {
                let _ = unsafe { KillTimer(Some(window), TIMER_ID) };
            }
        }
        ASK => {
            if let Some(answer) = ANSWER.get() {
                answer(match what.0 {
                    CLOSE => Ask::Close,
                    asked => Ask::Open {
                        in_front: asked == OPEN_IN_FRONT,
                    },
                });
            }
        }
        _ => return unsafe { DefWindowProcW(window, message, what, more) },
    }
    LRESULT(0)
}

/// The hidden window of every widget that's running, this one included.
fn widgets() -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    while let Ok(next) =
        unsafe { FindWindowExW(Some(HWND_MESSAGE), found.last().copied(), CLASS, None) }
    {
        found.push(next);
    }
    found
}

fn is_open(widget: HWND) -> bool {
    unsafe { IsWindowVisible(HWND(GetPropW(widget, PANEL).0)) }.as_bool()
}

fn process(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    id
}

fn ask(widget: HWND, what: usize) {
    // It fails if that widget has just quit, which is fine.
    let _ = unsafe { PostMessageW(Some(widget), ASK, WPARAM(what), LPARAM(0)) };
}

fn toggle_all() {
    let widgets = widgets();
    if widgets.iter().all(|&widget| is_open(widget)) {
        return close_all();
    }
    let front = widgets
        .iter()
        .position(|&widget| !unsafe { GetPropW(widget, TYPED) }.is_invalid())
        .unwrap_or(0);
    for (index, &widget) in widgets.iter().enumerate() {
        if index != front {
            ask(widget, OPEN);
        }
    }
    if let Some(&widget) = widgets.get(front) {
        // Windows lets only the program that got the hotkey come to the front, or
        // one that it names.
        let _ = unsafe { AllowSetForegroundWindow(process(widget)) };
        ask(widget, OPEN_IN_FRONT);
    }
}

pub fn close_all() {
    for widget in widgets() {
        ask(widget, CLOSE);
    }
}

/// To be called when this widget is no longer in front. Closes them all, unless
/// it's another of them that now is.
pub fn left() {
    thread::spawn(|| {
        // For a moment, nothing is in front.
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(20));
            let front = unsafe { GetForegroundWindow() };
            if front.is_invalid() {
                continue;
            }
            let front = process(front);
            if widgets().iter().any(|&widget| process(widget) == front) {
                return;
            }
            break;
        }
        close_all();
    });
}
