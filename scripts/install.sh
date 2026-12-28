#!/bin/zsh
# Puts a packaged Yunfan.app in the place of the installed one. When the network does not come back,
# the one before is put back.
# Usage: scripts/install.sh [APP]   (target/package/Yunfan.app without one)
set -e
root=${0:A:h:h}
new=${1:-$root/target/package/Yunfan.app}
app=/Applications/Yunfan.app
before=$(mktemp -d)/Yunfan.app

codesign --verify --deep "$new"
running() { pgrep -f "$app/Contents/MacOS" >/dev/null; }
quit() {
  # In front it would ask the user first, and be killed below before it could end properly.
  if lsappinfo info -only bundleid "$(lsappinfo front)" | grep -q io.github.myxiaoao.yunfan; then
    osascript -e 'tell application "Finder" to activate' >/dev/null 2>&1 || true
    sleep 0.5
  fi
  osascript -e 'tell application id "io.github.myxiaoao.yunfan" to quit' >/dev/null 2>&1 || true
  for _ in {1..10}; do running || return 0; sleep 0.5; done
  pkill -f "$app/Contents/MacOS" || true
  sleep 1
}
# The TUN's address, when the one before had it.
has_tun() { ifconfig | grep -q 'inet 198.18.0.1'; }
# Its kernel too: the address alone can be there a moment before that ends.
has_kernel() { pgrep -f "yunfan/sing-box run" >/dev/null; }
back() { for _ in {1..25}; do has_tun && has_kernel && sleep 2 && has_kernel && return 0; sleep 1; done; return 1; }
put() { quit; mkdir -p "$app"; rsync -a --delete "$1/" "$app/"; open -g "$app"; }

if [[ ! -d $app ]] || ! has_tun; then
  put "$new"
  echo "installed"
  exit
fi
ditto "$app" "$before"
put "$new"
if back; then
  rm -rf "${before:h}"
  echo "installed, and the network is back"
else
  put "$before"
  back && echo "the network did not come back: the app before is in its place again"
  exit 1
fi
