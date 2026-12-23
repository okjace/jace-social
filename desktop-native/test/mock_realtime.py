"""A tiny stand-in for Supabase Realtime, for testing the app's live updates locally (stdlib only).

    python3 desktop-native/test/mock_realtime.py [port]        (default 8790)

Speaks just enough of the Phoenix websocket protocol: answers phx_join with ok and heartbeats.
To send a live event to every connected app:

    curl 'http://127.0.0.1:<port+1>/send?event=message' -d '{"from": "...", "name": "Steve", "id": 3}'

Run the app with JACE_API_BASE=http://127.0.0.1:8787 JACE_TOKEN=test JACE_REALTIME_URL=http://127.0.0.1:<port>
(next to native-test/mock_api.py).
"""
import base64, hashlib, json, socket, struct, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8790
clients = []          # (socket, topic)
lock = threading.Lock()
log = lambda *a: print(*a, flush=True)


def send_frame(sock, text):
    data = text.encode()
    head = bytes([0x81])
    n = len(data)
    head += bytes([n]) if n < 126 else (bytes([126]) + struct.pack(">H", n) if n < 65536 else bytes([127]) + struct.pack(">Q", n))
    sock.sendall(head + data)


def read_frame(sock):
    def need(n):
        buf = b""
        while len(buf) < n:
            c = sock.recv(n - len(buf))
            if not c:
                raise ConnectionError
            buf += c
        return buf
    b1, b2 = need(2)
    n = b2 & 0x7F
    if n == 126: n = struct.unpack(">H", need(2))[0]
    elif n == 127: n = struct.unpack(">Q", need(8))[0]
    mask = need(4) if b2 & 0x80 else b"\0\0\0\0"
    data = bytes(x ^ mask[i % 4] for i, x in enumerate(need(n)))
    return b1 & 0x0F, data


def serve(sock):
    req = b""
    while b"\r\n\r\n" not in req:
        req += sock.recv(4096)
    head = req.decode(errors="replace")
    key = [l.split(":", 1)[1].strip() for l in head.split("\r\n") if l.lower().startswith("sec-websocket-key")][0]
    accept = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
    sock.sendall(f"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n".encode())
    log("connected:", head.split("\r\n")[0].split("?")[0])
    try:
        while True:
            op, data = read_frame(sock)
            if op == 8:
                break
            if op == 9:
                continue
            msg = json.loads(data)
            if msg["event"] == "phx_join":
                with lock:
                    clients.append((sock, msg["topic"]))
                log("joined", msg["topic"], "config", json.dumps(msg["payload"].get("config")))
            elif msg["event"] == "heartbeat":
                log("heartbeat")
            send_frame(sock, json.dumps({"topic": msg["topic"], "event": "phx_reply", "ref": msg.get("ref"),
                                         "payload": {"status": "ok", "response": {}}}))
    except (ConnectionError, OSError):
        pass
    with lock:
        clients[:] = [c for c in clients if c[0] is not sock]
    log("disconnected")


class Control(BaseHTTPRequestHandler):
    def do_POST(self):
        event = parse_qs(urlparse(self.path).query).get("event", ["message"])[0]
        payload = json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"{}")
        with lock:
            targets = list(clients)
        for s, topic in targets:
            send_frame(s, json.dumps({"topic": topic, "event": "broadcast", "ref": None,
                                      "payload": {"type": "broadcast", "event": event, "payload": payload}}))
        log("sent", event, "to", len(targets))
        self.send_response(200); self.end_headers(); self.wfile.write(f"sent to {len(targets)}\n".encode())

    def log_message(self, *a):
        pass


threading.Thread(target=ThreadingHTTPServer(("127.0.0.1", PORT + 1), Control).serve_forever, daemon=True).start()
srv = socket.socket(); srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", PORT)); srv.listen()
log(f"realtime on ws://127.0.0.1:{PORT}, control on http://127.0.0.1:{PORT + 1}/send")
while True:
    c, _ = srv.accept()
    threading.Thread(target=serve, args=(c,), daemon=True).start()
