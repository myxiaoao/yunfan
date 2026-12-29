#!/usr/bin/env python3
"""Stands in for sing-box: accepts any config and serves MOCK_CONNECTIONS changing connections."""
import json, os, random, signal, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote

if sys.argv[1] in ("check", "rule-set"):
    sys.exit(0)
config_path, directory = (sys.argv[sys.argv.index(flag) + 1] for flag in ("-c", "-D"))
api = json.load(open(config_path))["experimental"]["clash_api"]
selected, mode = {}, {"mode": "rule"}


def count_in(name):
    with open(os.path.join(directory, name), "a") as file:
        file.write(".")


def reload(*_):
    """Says what the kernel says. A config can ask to be refused, or to end the kernel."""
    count_in("reloads")
    wish = json.load(open(config_path)).get("mock")
    if wish == "end":
        print("FATAL[0000] start service: mock", file=sys.stderr, flush=True)
        os._exit(1)
    print("ERROR[0000] reload service: mock" if wish == "refuse" else "INFO[0000] sing-box started (0.00s)",
          file=sys.stderr, flush=True)


signal.signal(signal.SIGHUP, reload)


def groups():
    found = [o for o in json.load(open(config_path))["outbounds"] if "outbounds" in o]
    return [{"name": o["tag"], "type": "Selector" if o["type"] == "selector" else "URLTest",
             "now": selected.get(o["tag"], o["outbounds"][0]), "all": o["outbounds"]} for o in found]


rng = random.Random(1)
count, serial, rows = int(os.environ.get("MOCK_CONNECTIONS", "3")), 0, []


def add():
    global serial
    serial += 1
    rows.append({"id": str(serial), "start": f"{serial:09}", "upload": 0, "download": 0, "rule": "rule_set=mock",
                 "rulePayload": "", "chains": [f"Node {serial % 9}", "PROXY"],
                 "metadata": {"host": f"host-{serial}.example", "destinationIP": "", "destinationPort": "443",
                              "processPath": f"/Applications/App {serial % 20} (me)"}})


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.headers["Authorization"] != f"Bearer {api['secret']}":
            return self.send_error(401)
        if self.path == "/configs":
            return self.reply(mode)
        if self.path == "/group":
            return self.reply({"proxies": groups()})
        if self.path == "/connections":
            del rows[: len(rows) // 50]
            while len(rows) < count:
                add()
            for row in rows:
                if rng.random() < 0.5:
                    row["download"] += rng.randrange(500_000)
        self.reply({"uploadTotal": 0, "downloadTotal": sum(r["download"] for r in rows), "connections": rows})

    def body(self):
        return json.loads(self.rfile.read(int(self.headers["Content-Length"])))

    def do_PATCH(self):
        mode.update(self.body())
        self.reply({})

    def do_PUT(self):
        body = self.body()
        selected[unquote(self.path.split("/")[2])] = body["name"]
        self.reply({})

    def do_POST(self):
        if self.path == "/cache/dns/flush":
            count_in("forgets")
        self.reply({})

    def do_DELETE(self):
        if self.path == "/connections":
            count_in("resets")
        self.reply({})

    def reply(self, value):
        body = json.dumps(value).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


host, port = api["external_controller"].split(":")
ThreadingHTTPServer((host, int(port)), Handler).serve_forever()
