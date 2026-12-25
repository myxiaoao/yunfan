#!/usr/bin/env python3
"""Writes the licenses of all that is built into Yunfan.app.
Usage: scripts/notices.py FILE   (after `nsh package` has made app/.nsh/rust)"""
import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
#: What runs in the app, and the command beside it.
PARTS = [(ROOT / "app/.nsh/rust/Cargo.toml", "nsh-app-app-native-macos-app"), (ROOT / "Cargo.toml", "yunfan-cli")]
NAMES = ("licen", "copying", "notice", "unlicense")
#: Icons in app/src/ui/icons and app/tray.svg.
LUCIDE = """Lucide icons (https://lucide.dev)
ISC License. Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT).
All other copyright (c) for Lucide are held by Lucide Contributors 2022.

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby
granted, provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN
AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
PERFORMANCE OF THIS SOFTWARE."""


def linked(manifest, name):
    """The packages of others that `name` is linked from: no build scripts, no tests."""
    command = ["cargo", "metadata", "--format-version", "1", "--manifest-path", str(manifest)]
    command += ["--filter-platform", "aarch64-apple-darwin"]
    data = json.loads(subprocess.run(command, check=True, capture_output=True).stdout)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n["deps"] for n in data["resolve"]["nodes"]}
    found, todo = set(), [i for i, p in packages.items() if p["name"] == name]
    if not todo:
        sys.exit(f"no package {name} in {manifest}")
    while todo:
        current = todo.pop()
        if current in found:
            continue
        found.add(current)
        todo += [d["pkg"] for d in nodes[current] if any(k["kind"] is None for k in d["dep_kinds"])]
    return [packages[i] for i in found if packages[i]["source"]]


def main():
    packages = {(p["name"], p["version"]): p for part in PARTS for p in linked(*part)}
    texts, plain = defaultdict(list), []
    for (name, version), package in sorted(packages.items()):
        title = f"{name} {version} ({package['license'] or 'see its repository'})"
        folder = Path(package["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(NAMES))
        for file in files:
            texts[file.read_text(errors="replace").strip()].append(title)
        if not files:
            plain.append(f"{title}  {package['repository'] or ''}")
    line = "\n\n" + "=" * 80 + "\n\n"
    parts = ["Yunfan contains the work of others, under these licenses.", LUCIDE]
    parts.append("These come without a file of their license, which is the one named here:\n\n" + "\n".join(plain))
    parts += ["\n".join(titles) + "\n\n" + text for text, titles in texts.items()]
    Path(sys.argv[1]).write_text(line.join(parts) + "\n")
    print(f"{len(packages)} packages, {len(plain)} without a file")


main()
