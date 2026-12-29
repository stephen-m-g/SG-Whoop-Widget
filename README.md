# Whoop Widget

A small Windows widget that sits on the desktop, behind your other windows, and
shows today's WHOOP recovery, HRV, resting heart rate, sleep and strain. Point at
a day in the week to see that day instead.

## Setup

Needs Node, Rust and the Microsoft C++ Build Tools.

    npm install
    npm run tauri dev      # run the widget with hot reload
    npm run tauri build    # make an installer
    npm run dev            # UI only, in a browser, with made-up data

Only one copy runs at a time, so quit the installed widget before `tauri dev`.

## Connecting WHOOP

1. In https://developer-dashboard.whoop.com, create an app with the redirect URL
   `http://localhost:3000/api/auth/callback` and the scopes `read:recovery`,
   `read:cycles` and `read:sleep`.
2. Paste its Client ID and secret into the widget. Both are kept in Windows
   Credential Manager, as is the login. They're checked with WHOOP before saving.
3. Choose Connect and sign in. Port 3000 must be free while you do.

The numbers refresh every 10 minutes. Drag the widget by any empty part. Its tray
icon can refresh now, start it with Windows, disconnect WHOOP, or quit.

## Layout

- `src/` – React UI
- `src-tauri/src/login.rs` – signing in, and storing the keys and login
- `src-tauri/src/whoop.rs` – fetching the week from WHOOP's API
- `src-tauri/src/lib.rs` – the window and tray
- `src-tauri/src/desktop.rs` – keeping it just above the desktop, even on Win+D
- `src-tauri/tauri.conf.json` – window size and behaviour
