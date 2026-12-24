#!/usr/bin/env python3
"""Stands in for sing-box: accepts any config and serves MOCK_CONNECTIONS changing connections."""
import json, os, random, signal, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote

if sys.argv[1] == "check":
    sys.exit(0)
config_path, directory = (sys.argv[sys.argv.index(flag) + 1] for flag in ("-c", "-D"))
api = json.load(open(config_path))["experimental"]["clash_api"]
selected, delays = {}, {}


def reload(*_):
    with open(os.path.join(directory, "reloads"), "a") as file:
        file.write(".")


signal.signal(signal.SIGHUP, reload)


def groups():
    found = [o for o in json.load(open(config_path))["outbounds"] if "outbounds" in o]
    return [{"name": o["tag"], "type": "Selector" if o["type"] == "selector" else "URLTest",
             "now": selected.get(o["tag"], o["outbounds"][0]), "all": o["outbounds"], "history": []} for o in found]


def proxies():
    tags = [o["tag"] for o in json.load(open(config_path))["outbounds"]]
    return {t: {"name": t, "type": "Mock", "history": [{"delay": delays[t]}] if t in delays else []} for t in tags}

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
        if self.path == "/group":
            return self.reply({"proxies": groups()})
        if self.path == "/proxies":
            return self.reply({"proxies": proxies()})
        if self.path.startswith("/group/"):
            name = unquote(self.path.split("/")[2])
            delays.update({t: 42 + 90 * i for i, t in enumerate(proxies()) if t in sum((g["all"] for g in groups() if g["name"] == name), [])})
            return self.reply({})
        if self.path == "/connections":
            del rows[: len(rows) // 50]
            while len(rows) < count:
                add()
            for row in rows:
                if rng.random() < 0.5:
                    row["download"] += rng.randrange(500_000)
        self.reply({"uploadTotal": 0, "downloadTotal": sum(r["download"] for r in rows), "connections": rows})

    def do_PUT(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        selected[unquote(self.path.split("/")[2])] = body["name"]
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
