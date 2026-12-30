# Whoop Widget

A small Windows widget that shows your WHOOP recovery, HRV, resting heart rate,
sleep, strain and calories. It stays out of sight until you press its hotkey.

Press Alt+Shift+W and it slides into the top left corner of the screen; press it
again, press Esc or click away and it goes back. Point at the recovery circle to bring out the rest, and click any
circle to open its page in the web app.

Alt+Shift+A opens or closes all of my widgets that are running at once.

## Setup

Needs Node, Rust and the Microsoft C++ Build Tools.

    npm install
    npm run tauri dev      # run the widget with hot reload
    npm run tauri build    # make an installer
    npm run dev            # UI only, in a browser, with made-up data

Only one copy runs at a time, so quit the installed widget before `tauri dev`. The
hotkey is Alt+Shift+E there, the shared one is Alt+Shift+D, and it's F2 in a browser. In a browser, /?states shows the
recovery circle at every score.

## Connecting WHOOP

1. In https://developer-dashboard.whoop.com, create an app with the redirect URL
   `http://localhost:3000/api/auth/callback` and the scopes `read:recovery`,
   `read:cycles` and `read:sleep`.
2. Paste its Client ID and secret into the widget. Both are kept in Windows
   Credential Manager, as is the login. They're checked with WHOOP before saving.
3. Choose Connect and sign in. Port 3000 must be free while you do.

Until it's connected, the widget comes out by itself when it starts.

The numbers refresh every 10 minutes, and when it opens. Its tray icon can refresh
now, start it with Windows, disconnect WHOOP, or quit.

## Layout

- `src/` – React UI
- `src-tauri/src/login.rs` – signing in, and storing the keys and login
- `src-tauri/src/whoop.rs` – fetching the week from WHOOP's API
- `src-tauri/src/pages.rs` – the web app's pages that the circles open
- `src-tauri/src/panel.rs` – the hotkey and the pop-up window
- `src-tauri/src/together.rs` – the hotkey shared with the other widgets, which have
  the same file
- `src-tauri/src/lib.rs` – the tray
- `src-tauri/tauri.conf.json` – window size and behaviour
