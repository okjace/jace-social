# Jace Social for desktop (native) - changelog

Releases are tagged `native-v<version>` (the Python app in `app/` keeps `app-v*`). Bump `version`
in Cargo.toml and add a section here; pushing to main builds and publishes it.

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
