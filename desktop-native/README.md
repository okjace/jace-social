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

## What it does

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
- **Direct messages, group chats, servers** with text, announcement, voice and forum channels,
  sorted by category. Make a server or join one with an invite (the + on the rail), answer its
  onboarding questions, and change it in **Server settings** (overview, channels, roles with every
  permission, members and their roles, kicks and bans, invites), if your roles allow. Group chats
  have their own settings (name, people, leave).
- **Calls and voice channels** in the app: ring a friend from their DM or profile, answer or
  decline (a native notification and a card in the window), join a voice channel or a group's call
  by clicking it. Mute, deafen, see who's speaking. **Share your screen** (on Linux through the
  desktop portal and PipeWire, so it works on Wayland; on Windows and macOS the main display) and
  watch others' screens, in the call or across the whole window. It speaks the same signalling as
  the website and the phone apps (`/calls`, `/voice/signal`, `/channels/{id}/voice`) over WebRTC
  (`webrtc-rs`): Opus sound and H.264 video (OpenH264). Pick your microphone and speakers in
  Settings.
- **Forums**: posts with tags, search, newest or recently active, new posts (title, tags, text),
  then each post is a chat of its own.
- **Messages**: history with smooth virtualised scrolling (older pages load as you scroll up and
  your place is kept), sending, replies (click a reply to jump to the original), reactions (quick
  picker, toggle), **editing** your own (Up arrow in an empty box edits your last one), deleting
  (yours, or anyone's with Manage messages; Shift skips the question), **pins** (pin, unpin, the
  pinned list with Jump), **slash commands** from the channel's bots (a picker above the box as you
  type `/`, with each command's options), unread badges (rail, lists, channels, window title, tray),
  mention highlights (you, your roles, @everyone), Markdown (bold, italics, underline, strike,
  spoilers, inline code and code blocks, quotes, headings, lists, links, masked links, mentions),
  link previews, typing indicators.
- **Profiles**: click anyone for theirs (banner, about me, pronouns, links, shared servers, message,
  call, add or remove friend); edit yours (picture, banner, name, handle, status, colour, links).
- **More than one account**: add another in Settings and switch between them; each one's session
  is in the keyring.
- **Updates itself**: it looks for a newer `native-v*` release on GitHub (on start and every 6
  hours, or when you ask), shows what's new and installs it when you say so (AppImage, the Linux
  binary, the Windows .exe, the macOS .app), then restarts. You can turn this off.
- **Pictures**: shown inline, click for full size. Animated GIFs and WebPs play while they're on
  screen (only their first frame if your account asks for less motion). Upload from the + button, drag and drop, or paste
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
  computer. Every layout works: classic, mirror (everything flipped), dock (servers in a bar at the
  bottom), top (servers across the top), members on the left, compact, wide, cards, centered and
  focus (no member list). Narrow windows use classic.
- **Animations** that cost nothing while nothing moves (`src/motion.rs`): list rows and buttons
  fade on hover and press, server icons round off and their marker grows, new messages slide and
  fade in, switching chats fades the new one in, windows grow in as they open, menus fade in,
  unread badges pop, toasts rise and fade, and sending a message glides you down to it. Each one is
  120-200 ms and asks for frames only until it ends. Settings -> Animations: follow your account's
  and the computer's "reduce motion" (GNOME / KDE settings, Windows' "Show animations", macOS'
  Reduce motion), or on, or off.
- **Invite links** open in the app: an invite page's "Open in the desktop app"
  (`jacesocial://invite/<code>`) and https://social.jace.company/<code> or `/invite/<code>` links
  clicked in a chat join the server straight away and open it, like the website; if joining fails
  you see why and the join box. Links that come before you've signed in are joined after. Codes
  are checked (`[A-Za-z0-9_-]{1,32}`); other links open in the browser. The app registers the link
  the first time it runs (Linux: a desktop entry and `xdg-mime`; Windows: `HKCU\Software\Classes\
  jacesocial`; macOS: `CFBundleURLTypes` in Info.plist), and Settings -> "Open invite links in this
  app" does it again (say, after the Python app took them).
- **One app at a time**: starting it again, or a link, brings the running app forward (and hands
  it the link) over a local socket on 127.0.0.1 that only answers whoever knows a secret in a file
  only you can read.
- **Everything else from the website** (0.3.0):
  - **Settings** laid out like the website's, with every tab: profile (and your Minecraft cape),
    status, appearance (themes, accent, background picture with see-through panels, your own CSS,
    text size, compact mode, pictures on or off, link previews, 24-hour time, Enter to send), voice,
    **sounds** (the website's built-in ringtones and message sounds, your own uploads, the shared
    library, when to play them), notifications (and everything you muted), links and privacy (who
    can message you, a public profile, the "Leaving Jace Social" warning with trusted sites, the
    "Show previews?" question), accounts (switch, add, link Jace and Minecraft, Jace messages,
    delete), **your bots** (make one, its token, code, picture, Public, On), developer mode, and
    this computer.
  - **Mute anything**: right-click a chat, channel, group or server (or a member) to mute or unmute
    it, mark it read, open its settings, report it, or copy its id (developer mode). Muted ones are
    dimmed, show no badges and make no sound.
  - **The sidebar** like the website's: Find people, Poly+, Appeals and Reports (Jace staff), the
    Jace bot, "Not friends", "typing…", folding categories (kept on this computer), the server
    banner and menu (invite, settings, rules, create channel or category, mute, report, leave), and
    a hover ⚙ / ＋ on channels and categories for people who manage them.
  - **Discover** (🧭 on the rail): servers, bots, apps and themes, with tags and search, joining,
    adding bots and apps to your servers, reporting, and staff verify / feature / remove.
  - **Theme Store**: use, try on, remix, publish, unpublish and delete themes; the **Theme editor**
    changes every colour, the glass, glows, corners, sizes, the font (Google Fonts are fetched and
    cached) and the layout while the whole app shows it.
  - **Messages**: right-click menu, report, copy id, the full emoji picker (recently used first) in
    the message box and for reactions, compact mode, the moderation "you're muted" note.
  - **Server settings** with the website's sections: Onboarding (rules, welcome, questions that
    give roles), Discovery, Apps (Minecraft Server Status and Chat Bridge), Bots, a custom invite
    link, pausing invites, exporting the server file, deleting or leaving; channel settings with
    category, slowmode, user limit and **permissions** (private channels, each role's or member's
    allow / deny).
  - **Pages**: Find people, Poly+ (chats and friends), the Jace bot's Announcements and Docs and
    "Talk to a person", and for Jace staff Reports, Appeals and Broadcast, plus mute / ban on
    profiles.
- **Fonts**: the computer's own UI font (Segoe UI, San Francisco, Inter / Noto Sans / DejaVu), plus
  the OS font fallback for emoji (in colour) and other scripts. Nothing is bundled.

Not yet:

- **Sending your camera** (you see others' cameras; you can share your screen).
- Stage channels' speaker requests and raised hands (you can join and listen).
- Calls between two native apps at the very same moment from both sides: webrtc-rs can't roll an
  offer back, so both keep theirs and the call settles on a retry after 10 s. With the website or
  a phone on the other side this doesn't happen (they yield).
- TURN over TCP or TLS (only UDP TURN and STUN are used).
- On Linux, screen sharing needs the desktop portal (`xdg-desktop-portal` with your desktop's
  backend) and PipeWire; sound needs ALSA (PipeWire and PulseAudio provide it) and the system's
  libopus.

## Numbers (Linux)

Measured with the release build on a small laptop (Intel Processor U300, 5 cores, Intel UHD
graphics, Linux 7.3, labwc on Wayland), signed in to the mock API below (three friends, a group chat and a server):

| | |
|---|---|
| Binary size | **24 MB** (stripped; was 17.9 MB before calls: WebRTC, OpenH264 and the portal client are most of the difference); **10.7 MB** as a .tar.gz |
| First frame on screen | **50-110 ms** after start |
| Friends, chats and servers shown | **280-440 ms** after start (most of it waiting for the API) |
| Memory while idle | **103 MB** resident, of which **30 MB** is the app's own (the rest is shared: the Mesa GPU driver, fonts and libraries) |
| CPU while idle | **~0 %** (10-20 ms of CPU time in a minute, window open, animations on or off: no frames are drawn at all while nothing happens) |
| Animations | **The same CPU per frame** with them on or off (mean 4.6 vs 4.8 ms, 95th percentile 27-29 ms both, over the 16-screen walkthrough); they add ~70 short-lived frames to it (460 vs 390) |

Measured headless (`cage` with its headless backend, so no stray input wakes the window):
`JACE_REPAINTS=1` logs why each frame was drawn (none between 20 and 80 s after starting),
`JACE_FRAMES=1` prints frame CPU times at the end of a `JACE_SHOTS` walkthrough and
`JACE_MOTION=on|off` overrides the animation setting:

```bash
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=gles2 JACE_FRAMES=1 JACE_MOTION=on \
  JACE_SHOTS=/tmp/shots JACE_API_BASE=http://127.0.0.1:8787 JACE_TOKEN=test cage -- target/release/jace-social
```

Nothing for calls runs until you make or join one: the call engine (a small Tokio runtime, two
threads) starts then, and the microphone opens only while you're in a call.


Why it's light:

- **No busy loop**: egui repaints only for input, a finished network call or a timer someone asked
  for (typing indicators fading out, the 2-minute presence ping). While idle it sleeps.
- **Plain threads** (an async runtime only during calls): 4 API workers and 3 image workers on blocking `ureq` calls,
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
cargo test -- --ignored        # also: sign-in against the real API (needs the internet), registering
                               # jacesocial:// in a throwaway home, and
                               # waits for a browser at http://127.0.0.1:8796/ for the call test
```

The tests include a whole call between two connections on this computer (sound one way, a screen
the other). `cargo test browser_interop -- --ignored --nocapture` then opening
http://127.0.0.1:8796/ in Chrome or Firefox (`test/webrtc_interop.html`) checks the same against a
browser's WebRTC: its tone and screen are decoded here, ours there.

Linux needs a C and C++ compiler, Rust (`rustup`) and the ALSA headers (`libasound2-dev` /
`alsa-lib`); libopus is opened at run time. Windows and macOS also need CMake (for Opus). Packages: `packaging/linux/build.sh` (tar.gz and
AppImage) and `packaging/macos/build.sh` (universal `.app` in a `.dmg`, on a Mac). Windows CI zips
the `.exe` (icon and version info come from `build.rs`).

### Trying it without an account

```bash
python3 test/mock_more.py 8787 &                    # the fake API the phone apps' CI uses, plus a forum and pins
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
| `src/ui_call.rs` | The Call tab: the call or voice / stage channel over the whole window |
| `src/ui_more.rs` | Profiles, pins, server and group settings, new servers, forums, onboarding, the call bar and stage |
| `src/ui_settings.rs` | Settings, like the website's (every tab) |
| `src/ui_side.rs` | The sidebar, right-click menus (mute and the rest), reports, staff moderation, channel permissions |
| `src/ui_pages.rs` | Discover, Theme Store and editor, Find people, Poly+, Reports, Appeals, Broadcast, the Jace bot's tabs |
| `src/ui_server_more.rs` | Server settings: Onboarding, Discovery, Apps, Bots, export |
| `src/sounds.rs` | Ringtones and message sounds (the website's built-in ones, and files) |
| `src/fonts.rs`, `src/emoji_picker.rs` | Fonts (and themes' Google Fonts), the emoji picker |
| `src/calls.rs` | Calls and voice rooms: signalling and WebRTC connections |
| `src/media.rs` | Sound (cpal, Opus, mixing), video (OpenH264), SDP tags |
| `src/capture.rs` | Screen capture (portal + PipeWire on Linux, xcap elsewhere) |
| `src/update.rs` | Updating from GitHub releases |
| `src/motion.rs` | Animations, Reduce motion, frame timing |
| `src/links.rs` | Invite links, one app at a time, registering `jacesocial://` |
| `src/images.rs` | Picture loading (animations too), cache and GPU upload |
| `src/desktop.rs` | Tray, notifications, start at login, browser |
| `src/secrets.rs`, `src/config.rs` | Keyring and this computer's settings |
| `src/shots.rs` | The screenshot walkthrough for tests |
