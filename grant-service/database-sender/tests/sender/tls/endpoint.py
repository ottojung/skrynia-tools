"""Disposable TLS endpoint. No external network and no real user credentials."""
import base64
import http.server
import json
import pathlib
import ssl
import sys

root = pathlib.Path(sys.argv[1])
statuses = iter([503, 201, 410])
seen = []
topics = []


class Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        count = int(self.headers["Content-Length"])
        body = self.rfile.read(count)
        assert len(body) == count and count > 86
        assert self.path == "/push"
        assert self.headers["Host"] == "example.com"
        assert self.headers["Content-Encoding"] == "aes128gcm"
        assert self.headers["Authorization"].startswith("vapid ")
        assert self.headers["TTL"] == "3600"
        topic = self.headers["Topic"]
        assert len(base64.urlsafe_b64decode(topic + "==")) == 16
        if len(topics) == 1:
            assert topic == topics[0], "retry must retain its generation topic"
        if len(topics) == 2:
            assert topic != topics[0], "new generation must use a new topic"
        topics.append(topic)
        status = next(statuses)
        seen.append(status)
        (root / "seen.json").write_text(json.dumps(seen))
        self.send_response(status)
        self.send_header("Content-Length", "0")
        self.end_headers()


server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(root / "leaf.pem", root / "leaf.key")


def check_sni(sock, name, ctx):
    assert name == "example.com"


context.set_servername_callback(check_sni)
server.socket = context.wrap_socket(server.socket, server_side=True)
(root / "port").write_text(str(server.server_port))
server.serve_forever()
