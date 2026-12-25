"""A fake Jace Social API for testing the native apps in CI (screenshots of signed-in screens).

    python3 native-test/mock_api.py [port]      (default 8787)

Answers the API paths the apps use with fixed data (see FIXTURES), accepts any token, and
remembers messages sent to it while it runs. No live events (the apps cope without them).
"""
import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

ME = "a" * 32
STEVE, ALEX, ZED, BOT = "b" * 32, "c" * 32, "d" * 32, "00000000000000000000000000000ace"
SID = "22222222-2222-2222-2222-222222222222"
GROUP = "33333333-3333-3333-3333-333333333333"
GENERAL, VOICE, RULES = "44444444-4444-4444-4444-444444444444", "55555555-5555-5555-5555-555555555555", "66666666-6666-6666-6666-666666666666"
LAB, LAB_MUTED = "77777777-7777-7777-7777-777777777777", "77777777-7777-7777-7777-777777777772"
AVATAR = "https://mc-heads.net/avatar/{}/64"


def person(uuid, name, **extra):
    return {"uuid": uuid, "name": name, "online": True, "status": "online", "uses_jace": True, "activity": None,
            "custom_status": None, "status_emoji": None, "minecraft_name": name, "jace_name": None,
            "avatar_url": AVATAR.format(name), "bio": None, "pronouns": None, "accent_color": None, "links": [],
            "unread": 0, "handle": name.lower(), **extra}


PEOPLE = {
    ME: person(ME, "jace_deb", custom_status="building", status_emoji="🔨"),
    STEVE: person(STEVE, "Steve", activity={"type": "playing", "version": "1.21.1", "loader": "fabric",
                                            "server": "play.example.net"}, unread=2,
                   bio="Builder of castles and very long bridges.", pronouns="he/him", accent_color="#4f8fd6",
                   links=[{"label": "My builds", "url": "https://example.net/builds"}]),
    ALEX: person(ALEX, "Alex", status="idle"),
    ZED: person(ZED, "Zed", online=False, status="offline"),
    BOT: person(BOT, "Jace", is_bot=True, avatar_url=None, minecraft_name=None),
}
NOW = time.time()


def at(minutes_ago):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(NOW - minutes_ago * 60))


DMS = {
    STEVE: [
        {"id": 1, "sender": STEVE, "recipient": ME, "body": "hey! want to build a castle on the server?", "created_at": at(30)},
        {"id": 2, "sender": ME, "recipient": STEVE, "body": "yes!! **after dinner**", "created_at": at(28),
         "reactions": [{"emoji": "👍", "count": 1, "me": False}]},
        {"id": 3, "sender": STEVE, "recipient": ME, "body": "cool, I'll be on play.example.net", "created_at": at(5), "reply_to": 2},
    ],
}
CHANNELS = {
    GENERAL: [
        {"id": 10, "sender": None, "kind": "system", "body": "Alex joined the server", "created_at": at(120), "channel_id": GENERAL},
        {"id": 11, "sender": ALEX, "body": "welcome everyone! check out https://social.jace.company", "created_at": at(60),
         "channel_id": GENERAL, "reactions": [{"emoji": "🎉", "count": 3, "me": True}]},
        {"id": 12, "sender": STEVE, "body": "who's online tonight?", "created_at": at(10), "channel_id": GENERAL},
        {"id": 13, "sender": BOT, "body": "🎲 You rolled **4** (1-6)", "created_at": at(2), "channel_id": GENERAL},
    ],
    GROUP: [{"id": 20, "sender": ALEX, "body": "group project time 🛠️", "created_at": at(15), "channel_id": GROUP}],
}

ROLES = [
    {"id": "r-admin", "server_id": SID, "name": "Admin", "color": "#e0605a", "icon": "⭐", "position": 2, "permissions": 1073741824,
     "hoist": True, "mentionable": False, "is_default": False},
    {"id": "r-everyone", "server_id": SID, "name": "@everyone", "color": None, "icon": None, "position": 0, "permissions": 125455,
     "hoist": False, "mentionable": False, "is_default": True},
]
SERVER = {
    "server": {"id": SID, "name": "Jace Craft", "icon_url": None, "description": "The official Jace server", "owner": ME,
               "invite_code": "abc123", "vanity": "jacecraft", "banner_url": None, "accent_color": "#3ddc84", "rules": "Be kind",
               "welcome": {}, "onboarding": [], "system_channel": GENERAL, "invites_paused": False, "created_at": at(10000)},
    "role": "owner", "perms": 2147483647, "owner": True, "top": 1000000000, "roles": ROLES, "overrides": [], "onboarded": True,
    "channels": [
        {"id": "c-info", "server_id": SID, "name": "Info", "topic": None, "position": 0, "kind": "category"},
        {"id": RULES, "server_id": SID, "name": "rules", "topic": "Read me first", "position": 1, "kind": "announcement", "parent_id": "c-info"},
        {"id": GENERAL, "server_id": SID, "name": "general", "topic": "Say hi!", "position": 2, "kind": "text", "unread": 2},
        {"id": VOICE, "server_id": SID, "name": "Hangout", "topic": None, "position": 3, "kind": "voice"},
    ],
    "members": [dict(PEOPLE[ME], role="owner", roles=["r-admin"]), dict(PEOPLE[STEVE], role="member", roles=[]),
                dict(PEOPLE[ALEX], role="member", roles=[]), dict(PEOPLE[BOT], role="member", roles=[])],
    "voice": [{"channel_id": VOICE, "uuid": ALEX, "muted": False, "deafened": False, "streaming": False}],
}

FIXTURES = {
    "/me": dict(PEOPLE[ME], display_name=None, minecraft_linked=True, jace_linked=True, inbox="demo-inbox",
                realtime={"url": "", "key": ""}, settings={"muted": [LAB_MUTED]}, onboarded=True),
    "/friends": {"friends": [PEOPLE[STEVE], PEOPLE[ALEX], PEOPLE[ZED]], "incoming": [person("e" * 32, "Notch", online=False)],
                 "outgoing": [person("f" * 32, "Herobrine", online=False)]},
    "/groups": {"groups": [{"id": GROUP, "name": "Build team", "icon_url": None, "owner": ME,
                            "members": [PEOPLE[ME], PEOPLE[STEVE], PEOPLE[ALEX]], "unread": 1, "last_message_at": at(15)}]},
    # channels: each channel's unread count; the muted one (settings.muted) doesn't count on the badge (3, not 12)
    "/servers": {"servers": [{"id": SID, "name": "Jace Craft", "icon_url": None, "role": "owner", "unread": 2, "channels": {GENERAL: 2}},
                             {"id": LAB, "name": "Redstone Lab", "icon_url": None, "role": "member", "unread": 12,
                              "channels": {"77777777-7777-7777-7777-777777777771": 3, LAB_MUTED: 9}}]},
    f"/servers/{SID}": SERVER,
    "/bots": {"bots": [dict(PEOPLE[BOT], uuid="0" * 31 + "b", name="Helper", bio="Says hi and counts", bot_public=False, bot_enabled=True,
                            has_program=False, has_code=True, bot_commands=[])]},
    "/bots/directory": {"bots": [dict(PEOPLE[BOT], official=True, bio="The official Jace bot")]},
    f"/channels/{GENERAL}/commands": {"commands": [{"bot": BOT, "bot_name": "Jace", "avatar_url": None, "name": "roll",
                                                    "description": "Roll a die", "options": []}]},
    f"/channels/{GENERAL}/pins": {"messages": [], "people": {}},
    f"/servers/{SID}/bans": {"bans": []},
    "/calls/ice": {"ice_servers": [{"urls": "stun:stun.l.google.com:19302"}], "relay": False},
    # the same version as the test build, so no update prompt covers the screenshots
    # Poly+ (server/lib/polyplus.ts): linked, one friend online, one chat
    "/polyplus": {"linked": True, "available": True, "name": "Steve", "uuid": "1" * 32},
    "/polyplus/friends": {"friends": [{"uuid": "2" * 32, "name": "Alex", "avatar_url": None, "online": True, "best": True, "since": "2026-01-01T00:00:00Z"}],
                          "incoming": [{"id": 5, "uuid": "3" * 32, "name": "Notch", "avatar_url": None, "at": "2026-12-01T00:00:00Z"}], "outgoing": []},
    "/polyplus/chats": {"chats": [{"id": 7, "kind": "dm", "name": "Alex", "avatar_url": None, "unread": True,
                                   "members": [{"uuid": "1" * 32, "name": "Steve", "avatar_url": None}, {"uuid": "2" * 32, "name": "Alex", "avatar_url": None}],
                                   "last_message": {"content": "want to play?", "sender": "2" * 32, "sender_name": "Alex", "sent_at": "2026-12-17T10:00:00Z"}}]},
    "/polyplus/chats/7/messages": {"me": "1" * 32, "messages": [
        {"id": 1, "uuid": "2" * 32, "name": "Alex", "avatar_url": None, "content": "want to play?", "sent_at": "2026-12-17T10:00:00Z", "edited_at": None}]},
    "/releases/mobile": {"version": "2.0.1", "notes": "", "page": "https://github.com/okjace/jace-social/releases", "downloads": []},
}
next_id = [100]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        sys.stderr.write("mock: " + fmt % args + "\n")

    def reply(self, code, data):
        body = json.dumps(data).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def route(self, method):
        url = urlparse(self.path)
        path, q = url.path.removeprefix("/api/v1"), parse_qs(url.query)
        n = int(self.headers.get("Content-Length") or 0)
        try:
            body = json.loads(self.rfile.read(n) or b"{}") if n else {}
        except ValueError:
            body = {}
        if not self.headers.get("Authorization", "").startswith("Bearer "):
            return self.reply(401, {"error": "Sign in first"})
        if method == "GET" and path in FIXTURES:
            return self.reply(200, FIXTURES[path])
        if path == "/messages":                                 # direct messages
            if method == "GET":
                msgs = DMS.get((q.get("with") or [""])[0], [])
                return self.reply(200, {"messages": msgs, "replies": replies_for(msgs)})
            who = body.get("to", "")
            return self.reply(200, {"message": add(DMS.setdefault(who, []), recipient=who, body=body.get("body", ""),
                                                   reply_to=body.get("reply_to"))})
        if path.startswith("/channels/") and path.endswith("/messages"):     # group chats and server channels
            cid = path.split("/")[2]
            if method == "GET":
                msgs = CHANNELS.get(cid, [])
                return self.reply(200, {"messages": msgs, "people": PEOPLE, "replies": replies_for(msgs), "perms": 2147483647})
            return self.reply(200, {"message": add(CHANNELS.setdefault(cid, []), channel_id=cid, body=body.get("body", ""),
                                                   reply_to=body.get("reply_to"))})
        if path.startswith("/invites/") and method == "POST":  # joining from an invite link
            if path.split("/")[2] == "expired":
                return self.reply(404, {"error": "This invite is invalid or has expired"})
            return self.reply(200, {"server": {"id": SID, "name": "Jace Craft", "icon_url": None, "members": 4, "online": 3}, "already": True})
        if path == "/users" and method == "GET":                # Find people
            return self.reply(200, {"users": [dict(PEOPLE[ZED], is_friend=True)]})
        if path == "/polyplus/chats/7/messages" and method == "POST":
            next_id[0] += 1
            return self.reply(200, {"id": next_id[0], "uuid": "1" * 32, "name": "Steve", "avatar_url": None, "content": body.get("content", ""),
                                    "sent_at": "2026-12-17T10:01:00Z", "edited_at": None})
        if path.startswith("/polyplus/dm/"):
            return self.reply(200, {"id": 7})
        if path.startswith("/users/"):
            uid = path.split("/")[2]
            return self.reply(200, dict(PEOPLE.get(uid, PEOPLE[ZED]), is_friend=uid != ME, is_you=uid == ME,
                                        mutual_servers=[{"id": SID, "name": "Jace Craft", "icon_url": None}]))
        if path.startswith("/bots/") and method == "GET":
            return self.reply(200, {"bot": FIXTURES["/bots"]["bots"][0], "owner": PEOPLE[ME], "commands": [], "official": False,
                                    "program": None, "code": "bot.on(\"message\", (msg) => {\n  if (msg.text === \"hi bot\") msg.reply(\"Hi!\");\n});\n"})
        if method == "GET" and path.startswith("/channels/") and path.endswith("/commands"):
            return self.reply(200, {"commands": []})
        if method == "GET" and path.startswith("/channels/") and path.endswith("/pins"):
            return self.reply(200, {"messages": [], "people": {}})
        if method != "GET":
            return self.reply(200, {"ok": True})               # anything else that changes something: fine
        return self.reply(404, {"error": f"The mock API doesn't know {path}"})

    def do_GET(self):
        self.route("GET")

    def do_POST(self):
        self.route("POST")

    def do_PATCH(self):
        self.route("PATCH")

    def do_PUT(self):
        self.route("PUT")

    def do_DELETE(self):
        self.route("DELETE")


def replies_for(msgs):
    ids = {m.get("reply_to") for m in msgs if m.get("reply_to")}
    everything = [m for lst in list(DMS.values()) + list(CHANNELS.values()) for m in lst]
    return {str(m["id"]): {"id": m["id"], "sender": m["sender"], "body": m["body"], "attachments": 0}
            for m in everything if m["id"] in ids}


def add(lst, **fields):
    next_id[0] += 1
    m = {"id": next_id[0], "sender": ME, "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "reactions": [], **fields}
    lst.append(m)
    return m


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8787
    print(f"mock Jace Social API on http://0.0.0.0:{port}/api/v1", flush=True)
    ThreadingHTTPServer(("0.0.0.0", port), Handler).serve_forever()
