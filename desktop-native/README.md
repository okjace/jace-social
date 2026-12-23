# Jace Social for desktop (native)

A native Jace Social app for Windows, macOS and Linux (Wayland and X11), written in Rust. The UI
is drawn on the GPU with [egui](https://github.com/emilk/egui) (OpenGL through `glow`). There is
**no web view**: unlike the Python app in `../app/` (PySide6 + QtWebEngine wrapping the website),
this one talks to the Jace Social API at `https://social.jace.company/api/v1` itself, like the
native phone apps in `../ios/` and `../android/`.

## Why egui

I compared the three Rust GPU toolkits on what this app needs most:

| | egui | iced | Slint |
|---|---|---|---|
| Long, smooth chat lists | Yes: you control layout, so variable-height rows are virtualised by hand (only visible rows painted, heights cached) | Has a `lazy` widget but no virtual list for variable heights | Good virtual `ListView`, but rows must be declared in `.slint` |
| Rich text (Markdown, mentions, links) | Yes: `LayoutJob` text with per-range styles, galleys you can hit-test | Rich text works, harder to hit-test inside paragraphs | `StyledText` is limited; inline images and hit-testing are hard |
| Text input / IME | Mature, with IME (Wayland, X11, Windows, macOS) | Good since 0.13 | Good |
| Accessibility | AccessKit built in (screen readers on all three OSes) | Not shipped yet | AccessKit |
| Idle CPU | Redraws only on input or `request_repaint`: 0 % when idle | Event driven too | Event driven |
| Binary / start-up | Small; OpenGL backend starts fastest | wgpu: bigger, slower first frame | Small |
| Licence | MIT / Apache | MIT | GPLv3 or royalty-free with attribution |

**egui won** on the chat list and rich text, which are most of this app, and it ships
accessibility today. Its usual weak spot, layout being redone every frame, doesn't matter here:
message layouts are cached and only the visible rows are painted.

## What it does (milestone 1)

- **Sign in** with Jace (opens the system browser, then polls `/auth/jace/poll`) or with Minecraft
  (Microsoft device code: `/auth/minecraft` + `/auth/minecraft/poll`). The session token is stored
  in the **OS keyring** (Keychain, Windows Credential Manager, Secret Service). Only if a Linux
  desktop has no keyring at all does it fall back to a file only your user can read. The token is
  never logged.
- **Live updates** on the same Supabase Realtime channel as the website (`connectLive` in
  `server/lib/client.ts`): the Phoenix websocket protocol on one thread with blocking reads, a
  25 s heartbeat and reconnection with backoff. After a reconnect it reloads what it missed.
- **Friends** with presence and activity (online / idle / Do Not Disturb, playing Minecraft...),
  friend requests (accept, decline, cancel, add by name).
- **Direct messages, group chats, servers** with text and announcement channels, sorted by
  category. **Voice channels, forums and calls open in the browser** (`/app#join_voice=...`,
  `/app#call=...`), since calls aren't in this milestone.
- **Messages**: history with smooth virtualised scrolling (older pages load as you scroll up and
  your place is kept), sending, replies (click a reply to jump to the original), reactions (quick
  picker, toggle), deleting your own, unread badges (rail, lists, channels, window title, tray),
  mention highlights (you, your roles, @everyone), Markdown (bold, italics, underline, strike,
  spoilers, inline code and code blocks, quotes, headings, lists, links, masked links, mentions),
  link previews, typing indicators.
- **Pictures**: shown inline, click for full size. Upload from the + button, drag and drop, or paste
  (Ctrl/Cmd+V). Uploads go straight to storage through `/uploads`. If storage refuses one, it asks
  again with `{avoid: [provider]}` so the server picks another (Supabase storage).
- **Native notifications** for new messages and friend requests, following your account's settings
  (Do Not Disturb, "mentions only", muted chats). On Linux, clicking one opens that chat.
- **Tray icon** with the unread count drawn on it (StatusNotifierItem on Linux, without GTK; system
  tray on Windows; menu bar on macOS). Closing the window keeps the app running in the tray (on
  Wayland it minimises, since Wayland apps can't hide their own window).
- **Start at login** (XDG autostart / registry Run key / Launch Agent), started with `--hidden`.
- **Themes**: your account's `settings.theme`, `accent`, `font_scale` and `theme_vars` (every colour,
  glass, glows, corners, sizes from `server/lib/themeVars.ts`), applied like
  `server/lib/theme.ts`, with all twelve built-in themes. The Glass dark look has frosted panels over
  three soft glows and the green accent. You can also force Glass dark, Light or Dark on this
  computer. The "focus" layout hides the member list; "mirror" and "dock" show as classic for now.
- **Fonts**: the computer's own UI font (Segoe UI, San Francisco, Inter / Noto Sans / DejaVu), plus
  the OS font fallback for emoji (in colour) and other scripts. Nothing is bundled.

Not yet: voice and video calls, screen sharing, editing messages, slash commands, pins, profiles,
server and group settings, creating servers (the + opens the website), the account switcher, and
auto-update.

## Numbers (Linux)

Measured with the release build on a small laptop (Intel Processor U300, 5 cores, Intel UHD
graphics, Linux 7.3, labwc on Wayland), signed in to the mock API below (three friends, a group chat and a server):

| | |
|---|---|
| Binary size | **17.9 MB** (stripped; links only glibc, everything else is built in or loaded at run time); **8 MB** as a .tar.gz |
| First frame on screen | **75-105 ms** after start |
| Friends, chats and servers shown | **310-420 ms** after start (most of it waiting for the API) |
| Memory while idle | **93-97 MB** resident, of which **30 MB** is the app's own (the rest is shared: the Mesa GPU driver, fonts and libraries) |
| CPU while idle | **~0 %** (10 ms of CPU time in a minute, window open; it only wakes for events and a 2-minute presence ping) |


Why it's light:

- **No busy loop**: egui repaints only for input, a finished network call or a timer someone asked
  for (typing indicators fading out, the 2-minute presence ping). While idle it sleeps.
- **Plain threads, no async runtime**: 4 API workers and 3 image workers on blocking `ureq` calls,
  with one shared keep-alive connection pool. The live connection is one thread.
- **Pictures are shrunk to the size they're shown at** before going to the GPU, and the least
  recently used are dropped past 160 MB.
- **Message layouts are cached** per message and width. Only rows on screen are painted.
- **Lean release build**: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, stripped. Only the
  PNG, JPEG, GIF and WebP image decoders. TLS is rustls with `ring`, and nothing is linked but libc
  (OpenGL, Wayland, X11 and D-Bus are loaded at run time).

## Building

```bash
cargo build --release          # target/release/jace-social
cargo test                     # unit tests
cargo test -- --ignored        # also tests sign-in against the real API (needs the internet)
```

Linux needs only a C compiler and Rust (`rustup`). Packages: `packaging/linux/build.sh` (tar.gz and
AppImage) and `packaging/macos/build.sh` (universal `.app` in a `.dmg`, on a Mac). Windows CI zips
the `.exe` (icon and version info come from `build.rs`).

### Trying it without an account

```bash
python3 ../native-test/mock_api.py 8787 &           # the fake API the phone apps' CI uses
python3 test/mock_realtime.py 8790 &                # a tiny stand-in for Supabase Realtime
JACE_API_BASE=http://127.0.0.1:8787 JACE_TOKEN=test JACE_REALTIME_URL=http://127.0.0.1:8790 cargo run
# send it a live event:
curl -X POST 'http://127.0.0.1:8791/send?event=typing' -d '{"dm":true,"from":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Steve"}'
```

With `JACE_API_BASE` set, the keyring is never touched (the session is `JACE_TOKEN`). Add
`JACE_SHOTS=<folder>` and it walks through the main screens, saves a screenshot of each and quits
(CI does this). `JACE_TIMING=1` prints how long the first frame and the lists took, and `JACE_REPAINTS=1`
prints why each frame was drawn (handy if idle CPU ever creeps up).

## Releasing

`.github/workflows/desktop-native.yml` builds Linux (tar.gz + AppImage), Windows (zip) and macOS
(universal dmg) on every push and pull request that touches `desktop-native/`. When
`Cargo.toml`'s `version` has no `native-v<version>` tag yet and the push is on main, it publishes a
GitHub Release with that tag, using this version's section of `CHANGELOG.md`. It is never marked
"Latest", so the Python app's `app-v*` releases and its updater are unaffected. To release, bump the
version, add a changelog section and push.

## Code map

| File | What |
|---|---|
| `src/main.rs` | Window, options, `--hidden` |
| `src/app.rs` | State, worker pool, live events, notifications, tray, presence, sign-in flows |
| `src/ui.rs` | Screens: sign-in, rail, sidebars, friends, members, settings, picture viewer |
| `src/ui_chat.rs` | The virtualised message list and the message box |
| `src/markdown.rs` | Message formatting (a port of `server/components/Markdown.tsx`) |
| `src/api.rs`, `src/models.rs` | The API (`docs/api.md`) and its shapes (`server/lib/client.ts`) |
| `src/live.rs` | Supabase Realtime (Phoenix) client |
| `src/theme.rs` | Themes and the glass backdrop |
| `src/images.rs` | Picture loading, cache and GPU upload |
| `src/desktop.rs` | Tray, notifications, start at login, browser |
| `src/secrets.rs`, `src/config.rs` | Keyring and this computer's settings |
| `src/shots.rs` | The screenshot walkthrough for tests |
