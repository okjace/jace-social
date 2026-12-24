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
