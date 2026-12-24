"""The shared mock API (native-test/mock_api.py) plus what the native desktop app's newer screens
need: a forum with posts, a pinned message, a second server member list for settings.

    python3 desktop-native/test/mock_more.py [port]      (default 8787)
"""
import os
import sys
from http.server import ThreadingHTTPServer

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "native-test"))
import mock_api as m  # noqa: E402

FORUM, POST = "77777777-7777-7777-7777-777777777777", "88888888-8888-8888-8888-888888888888"
TAGS = [{"id": "t-help", "name": "Help", "emoji": "🆘"}, {"id": "t-idea", "name": "Idea", "emoji": "💡"}]

m.SERVER["channels"].append({"id": FORUM, "server_id": m.SID, "name": "help", "topic": "Ask anything", "position": 4,
                             "kind": "forum", "available_tags": TAGS})
m.FIXTURES[f"/channels/{FORUM}/posts"] = {
    "forum": {"id": FORUM, "name": "help", "kind": "forum", "topic": "Ask anything", "available_tags": TAGS, "server_id": m.SID},
    "can_post": True, "can_moderate": True,
    "posts": [
        {"id": POST, "title": "How do I join the server from the launcher?", "tags": ["t-help"], "author": m.PEOPLE[m.ALEX],
         "preview": "I installed Jace Launcher but the server list is empty, what am I missing?", "image": None,
         "locked": False, "pinned": True, "messages": 4, "created_at": m.at(300), "last_activity": m.at(5), "new": True},
        {"id": "99999999-9999-9999-9999-999999999999", "title": "Idea: a shared map of our builds", "tags": ["t-idea"],
         "author": m.PEOPLE[m.STEVE], "preview": "We could put every build on one map with links to screenshots.", "image": None,
         "locked": False, "pinned": False, "messages": 9, "created_at": m.at(2000), "last_activity": m.at(60), "new": False},
    ],
}
m.CHANNELS[POST] = [
    {"id": 40, "sender": m.ALEX, "body": "I installed Jace Launcher but the server list is empty, what am I missing?",
     "created_at": m.at(300), "channel_id": POST, "reactions": []},
    {"id": 41, "sender": m.STEVE, "body": "Press **Add server** and paste `play.example.net` 🙂", "created_at": m.at(20),
     "channel_id": POST, "reactions": [{"emoji": "👍", "count": 2, "me": False}]},
]
m.FIXTURES[f"/channels/{m.GENERAL}/pins"] = {"messages": [m.CHANNELS[m.GENERAL][1]], "people": m.PEOPLE}
m.CHANNELS[m.GENERAL][1]["pinned_at"] = m.at(30)

# Discover, the Theme Store and staff Reports (server/components/Discover.tsx, Themes.tsx, Moderation.tsx)
m.FIXTURES["/explore"] = {
    "staff": False, "tags": ["minecraft", "survival", "art", "gaming", "official"],
    "servers": [
        {"id": m.SID, "name": "Jace Craft", "icon_url": None, "banner_url": None, "accent_color": "#3ddc84", "summary": "The official Jace server - news, help and friends.",
         "tags": ["minecraft", "official"], "verified": True, "featured": True, "official": True, "members": 1240, "joined": True, "invite": None},
        {"id": "d1" * 16, "name": "Build Club", "icon_url": None, "banner_url": None, "accent_color": "#b07cf0", "summary": "Show off your builds, weekly themes and contests.",
         "tags": ["minecraft", "art"], "verified": True, "featured": False, "official": False, "members": 312, "joined": False, "invite": "build"},
        {"id": "d2" * 16, "name": "Hardcore Nights", "icon_url": None, "banner_url": None, "accent_color": "#e0605a", "summary": "One life. Weekly hardcore runs, voice every Friday.",
         "tags": ["survival", "gaming"], "verified": False, "featured": False, "official": False, "members": 88, "joined": False, "invite": "hc"},
        {"id": "d3" * 16, "name": "Pixel Painters", "icon_url": None, "banner_url": None, "accent_color": "#4f8fd6", "summary": "Pixel art and map art, tips and critiques.",
         "tags": ["art"], "verified": False, "featured": False, "official": False, "members": 1, "joined": False, "invite": "px"},
    ],
    "bots": [{"uuid": "e1" * 16, "name": "DiceBot", "avatar_url": None, "is_bot": True, "summary": "Roll dice, flip coins and pick random people.", "tags": ["games"],
              "verified": True, "featured": False, "official": False}],
    "apps": [{"id": "minecraft", "name": "Minecraft chat", "icon": "⛏", "summary": "Bridge a channel to your Minecraft server.",
              "description": "Messages go both ways, with player heads and join and leave notes.", "tags": [], "verified": True}],
}
m.FIXTURES["/themes"] = {"staff": False, "themes": [
    {"id": "th1", "name": "Sunset", "description": "Warm orange glass with pink glows.", "base": "dark", "css": "", "has_css": False,
     "vars": {"--green": "#ff8a4c", "--glow-a-color": "#ff5fa2", "--glow-b-color": "#ffb347", "--bg": "#1a1210"},
     "published": True, "verified": True, "removed": False, "installs": 214, "mine": False, "updated_at": m.at(500),
     "author": {"uuid": m.ALEX, "name": "Alex", "avatar_url": None}},
    {"id": "th2", "name": "Mint terminal", "description": "", "base": "terminal", "css": ":root { --green: #7affc1; }", "has_css": True, "vars": {},
     "published": True, "verified": False, "removed": False, "installs": 3, "mine": True, "updated_at": m.at(50),
     "author": {"uuid": m.ME, "name": "jace_deb", "avatar_url": None}},
]}
m.FIXTURES[f"/servers/{m.SID}/discovery"] = {"listing": {"discovery": "listed", "discovery_summary": "The official Jace server - news, help and friends.",
                                                       "discovery_tags": ["minecraft", "community"], "verified": True, "featured": False, "official": False}}
m.FIXTURES[f"/servers/{m.SID}/apps"] = {"apps": [{"app": "minecraft-status", "config": {"address": "play.example.net", "channel_id": None}, "created_at": m.at(3000)},
                                                 {"app": "minecraft-bridge", "config": {"channel_id": m.GENERAL, "has_key": True}, "created_at": m.at(2000)}]}
m.FIXTURES["/bots/directory"] = {"bots": [{"uuid": "e1" * 16, "name": "DiceBot", "avatar_url": None, "is_bot": True, "bio": "Roll dice and flip coins", "official": False},
                                          {"uuid": m.BOT, "name": "Jace", "avatar_url": None, "is_bot": True, "bio": "The official Jace bot", "official": True}]}
m.FIXTURES["/reports"] = {"open": 1, "people": {m.ALEX: {"uuid": m.ALEX, "name": "Alex", "display_name": None, "handle": "alex", "avatar_url": None},
                                                m.STEVE: {"uuid": m.STEVE, "name": "Steve", "display_name": None, "handle": None, "avatar_url": None}},
                          "reports": [{"id": 1, "kind": None, "reporter": m.ALEX, "target": m.STEVE, "scope": "c", "message_id": 2, "channel_id": m.GENERAL,
                                       "server_id": m.SID, "excerpt": "who's online tonight?", "reason": "spam", "details": "keeps posting this",
                                       "status": "open", "resolution": None, "resolved_by": None, "created_at": m.at(40)}]}



class Handler(m.Handler):
    """Invites: POST /invites/<code> joins (\"expired\" fails, like an expired invite)."""

    def route(self, method):
        path = self.path.split("?")[0].removeprefix("/api/v1")
        if method == "POST" and path.startswith("/invites/"):
            n = int(self.headers.get("Content-Length") or 0)
            if n:
                self.rfile.read(n)
            code = path.split("/")[2]
            if code == "expired":
                return self.reply(404, {"error": "This invite is invalid or has expired"})
            return self.reply(200, {"server": {k: m.SERVER["server"][k] for k in ("id", "name", "icon_url")}, "already": code == "again"})
        return super().route(method)


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
    print(f"mock Jace Social API (+ desktop extras) on http://0.0.0.0:{port}/api/v1", flush=True)
    ThreadingHTTPServer(("0.0.0.0", port), Handler).serve_forever()
