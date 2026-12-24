# Jace Social for desktop (native) - changelog

Releases are tagged `native-v<version>` (the Python app in `app/` keeps `app-v*`). Bump `version`
in Cargo.toml and add a section here; pushing to main builds and publishes it.

## 0.3.1
- Messages are fast: yours shows the moment you press Send (dimmed until the server has it, and
  back in the box if it couldn't be sent), new ones load at once, and chats have their own
  connections so they never wait behind pictures and other loading.
- The Call tab: 📺 in the call bar (or in the call's chat, or click "Voice connected") shows the
  call or voice channel over the whole window: everyone as a big tile with a green ring while they
  talk, shared screens big, and the call's buttons. On a stage, the speakers and the audience
  are apart.
- Muting a channel takes its messages out of the server's badge on the left.
- Picking a theme (or an accent, text size or background) shows it straight away, even if this
  computer was set to its own look; trying a theme from the Theme Store always shows it.
- Settings and other windows are solid now instead of see-through.
- A more modern look: plain icon buttons in the chat's top bar and the message box, flatter
  buttons, soft shadows under windows and menus, and a message box that lights up as you type.

## 0.3.0
- Everything from the website, looking like it:
  - Settings like the website's with every tab (sounds, notifications, links and privacy,
    accounts, your bots, developer mode and the rest), the website's ringtones and message sounds
    and your own, background pictures, your own CSS, compact mode, theme fonts.
  - Mute anything from a right-click menu (chats, channels, groups, servers, members); muted ones
    are dimmed and quiet. Mark read, settings, report and copy id are there too.
  - The website's sidebar: Find people, Poly+, Appeals and Reports for staff, the Jace bot,
    "Not friends", typing, folding categories, the server banner and its full menu.
  - Discover (servers, bots, apps, themes), the Theme Store and Theme editor.
  - Reporting messages, people, servers, channels, groups and themes; staff mute and ban.
  - Server settings: Onboarding, Discovery, Apps, Bots, custom link, pause invites, export, and
    channel permissions (private channels, allow / deny per role or member).
  - The emoji picker, the "Leaving Jace Social" link warning with trusted sites, "Show
    previews?", the member list's role sections and owner crown, the Jace bot's Announcements,
    Docs and "Talk to a person".

## 0.2.0
- Animations that cost nothing while nothing moves: list rows and buttons fade on hover and press,
  server icons round off and their marker grows, new messages slide and fade in, switching chats
  fades the new one in, windows grow in as they open, unread badges pop, toasts rise in and fade
  out, and sending a message glides you down to it. Settings -> Animations: follow your account
  and computer (Reduce motion), on or off.
- Invite links open in the app: "Open in the desktop app" on an invite page (jacesocial:// links),
  and invite links clicked in chats, join the server straight away and open it (like the website);
  if that fails you see why and the join box. Before you've signed in, it joins after.
- One app at a time: starting it again (or a link) brings the running one to the front.

## 0.1.0
- First native version: Rust + egui drawn on the GPU, no web view.
- Sign in with Jace (browser) or Minecraft (device code); the session is kept in the OS keyring.
- Friends with presence, direct messages, group chats, servers with text, announcement, voice and
  forum channels.
- Calls, voice channels and screen sharing in the app (WebRTC, Opus and H.264, talking with the
  website and the phone apps); pick your microphone and speakers in Settings.
- Forums: posts with tags, search, sorting, new posts, replies.
- Live updates, unread badges, mentions, Markdown, replies, reactions, editing (Up arrow edits your
  last message), pins, slash commands, pictures (view and upload, drag and drop, paste), animated
  GIFs and WebPs.
- Profiles, editing yours, server settings (overview, channels, roles, members, bans, invites),
  group settings, making and joining servers, onboarding questions.
- More than one account, switched in Settings.
- Updates itself from GitHub releases (asks first).
- Native notifications, tray icon with the unread count, start at login, your Jace Social theme
  with every layout (classic, mirror, dock, top, members on the left, compact, wide, cards,
  centered, focus).
