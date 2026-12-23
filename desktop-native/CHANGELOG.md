# Jace Social for desktop (native) - changelog

Releases are tagged `native-v<version>` (the Python app in `app/` keeps `app-v*`). Bump `version`
in Cargo.toml and add a section here; pushing to main builds and publishes it.

## 0.1.0
- First native version: Rust + egui drawn on the GPU, no web view.
- Sign in with Jace (browser) or Minecraft (device code); the session is kept in the OS keyring.
- Friends with presence, direct messages, group chats, servers with text and announcement channels
  (voice channels, forums and calls open in the browser).
- Live updates, unread badges, mentions, Markdown, replies, reactions, pictures (view and upload,
  drag and drop, paste).
- Native notifications, tray icon with the unread count, start at login, your Jace Social theme.
