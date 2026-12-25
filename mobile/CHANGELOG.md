# Jace Social phone app changelog

## 2.3.1
- **Unread numbers keep up** (Android): reading a chat or channel clears its badge, and its server's, straight away; the numbers also refresh when you come back to the app and every minute while it's open, so they don't go stale when a live update is missed.
- iPhone: no changes (rebuilt as 2.3.1).

## 2.3.0
- **Android gets the new look** (Android only): the website's glass + glow, like the iPhone app got in 2.2.0. Soft green, purple and blue glows sit behind every screen and follow your accent colour; content sits on see-through frosted panels with rounded corners. The message box floats over the chat, the tabs are a floating glass bar (with unread counts), servers are a grid of glass cards, a server opens with its banner, icon and how many members are online, and call and voice controls are round glass buttons. Chats has an "Online now" row of friends. The glows stay still (nothing moves on its own, so scrolling stays smooth), and they don't even fade in when animations are off on your phone or Less motion is on. Android 12 and newer soften the glows with a real blur.
- **Your own profile** (Android): tap your card in You (or your name or picture in a chat) to see your profile as others see it, change your status there (online, idle, do not disturb, invisible, or a custom status with an emoji) and open Edit profile. Switching accounts is in You → Settings → Accounts.
- **Invite links join straight away** (Android): opening an invite (jacesocial://invite/..., social.jace.company/invite/... or a social.jace.company/<code> link in a chat) joins the server and opens it. If it can't (an expired invite, you're banned, invites are paused), you see why and the join box with the code filled in. If you're signed out, you join right after signing in.
- **Muted channels don't count** on their server's unread badge (Android), like the website.
- **Full screen video** (Android): double-tap a camera or a shared screen in a call or voice channel for full screen, double-tap again (or Back) to leave.
- **Messages send instantly** (Android): your message shows straight away, a little faded until Jace Social has it; if it can't be sent, it's taken away and what you wrote goes back in the message box.
- iPhone: no changes (the iPhone apps share this version number, so they're rebuilt as 2.3.0).

## 2.2.1
- **Android no longer closes right after opening** when one of your group chats has no owner (its owner left or deleted their account). Anything the server sends that this version can't read now shows a message instead of closing the app.

## 2.2.0
- **iPhone gets a new look** that matches the website's glass + glow: soft green, purple and blue glows drift behind every screen, following your accent colour (they stay still with Reduce Motion), and content sits on frosted panels.
- **Liquid Glass on iOS 26**: the floating message box (its send button morphs in), call and voice controls, server cards, the call and voice bars, pop-up notices and the sign-in card use Apple's Liquid Glass. iOS 16 to 25 get frosted glass instead.
- **Servers** are a grid of glass cards; **a server** opens with its banner, icon and how many members are online.
- **Chats** has an "Online now" row of friends; **You** shows a profile card.
- **Sign-in** is a glass card with the logo and uses Apple's own sign-in sheet.
- Under the hood, Jace Social for iPhone is now a Swift package, so the Jace app for iPhone can include Jace Social too. Updating keeps you signed in.

## 2.1.0
- Jace Social moved to **social.jace.company**: the apps use the new address, and invite links on it open in the app (old links still work).
- **Poly+** (iPhone and Android): your Poly+ chats and friends (Polyfrost's, the ones in OneClient and Jace OneClient), at the top of Chats. Read and answer chats, message a Poly+ friend, accept or decline friend requests. Link Poly+ once in the Jace Social desktop app first: Jace Social never takes your Microsoft or Minecraft sign-in onto its server, so your computer does that part.
- **Find people** (iPhone and Android): the magnifying glass in Chats searches by @handle, display name, Jace or Minecraft name, like the website. Add them or message them from the results.
- **Report** (iPhone and Android): long-press someone else's message, or open a profile, to report it to Jace Social's staff, like on the website.
- **iPhone looks like iOS**: Apple's own system backgrounds and text colors, so the Liquid Glass bars of iOS 26 sit on the standard backgrounds; it's built with Xcode 26 when that's there. Light and dark follow Settings → Appearance (or your phone).
- **Android and older iPhones look like Jace OneClient**: its navy backgrounds and cards, blue-white text, its blue as the accent (until you pick another), and its green and red.

## 2.0.4
- The sign-in screen says "By making an account, you agree to the Terms of Service and Privacy Policy", with links to Jace Social's Terms and privacy page (it also links to Jace's).

## 2.0.3
- iPhone: the apps now install on jailbroken iPhones with AppSync (before: "missing application-identifier entitlement"), and stay signed in there. Sideloadly and AltStore / SideStore work as before.

## 2.0.2
- **Jace Social for older iPhones** (iOS 12 to 15: iPhone 5s, 6 and up), a separate app: the `ios12` download. Signing in, chats, group chats and servers, messages with photos, replies, reactions and formatting, calls with friends and voice channels (with your camera), group and server settings, bots with a code editor, friends, and your status.
- Notifications while it's closed: iOS lets it check for new messages every so often (not instantly - a sideloaded app can't get push notifications).
- Updates: it tells you when a new version is out, and AltStore / SideStore (iOS 12.2+) update it by themselves once Jace Social's source is added (You → Updates).

## 2.0.1
- Handles: everyone has their own unique @handle. Change yours in You → My profile (once a week).
- Add friends by their @handle.
- Profiles show people's @handle.

## 2.0.0
- Jace Social for phones is now a real app on both Android and iPhone, instead of the website in a frame: faster, smoother, and it looks like your phone.
- Everything is in it: friends, messages (photos and files, reactions, replies, pins, @mentions, bot slash commands), group chats, servers with their channels, voice channels and settings, profiles, your status and settings, bots, and invite links.
- Calls with friends and voice channels, with your camera. On Android you can share your screen too; on iPhone you see other people's screens.
- Notifications for messages, friend requests and calls while the app is in the background.
- Switch between your accounts (and bots you own) without signing in again.
- Updating from 1.x: sign in once more after installing.

## 1.0.0
- First release: Jace Social on Android and iPhone - friends, messages, servers, voice calls and voice channels, with the camera in calls.
- Invite links open in the app: on an invite page, tap **Open in the app**.
- It's the live Jace Social, so new features show up without updating the app.
