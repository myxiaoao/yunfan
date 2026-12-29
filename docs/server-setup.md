# Setting up a server with an AI agent

This page is for AI agents such as Claude Code or Codex that set up a proxy server of someone's own, for use with Yunfan (云帆) or another client. People find a text to send to their agent in the [README](../README.md#let-an-agent-set-up-a-server) ([简体中文](../README.zh-CN.md#让-agent-配置服务端)).

It sets up [sing-box](https://sing-box.sagernet.org/) with VLESS, REALITY and Vision on one TCP port. That needs no domain and no certificate, and Yunfan runs the same kernel. For several people with quotas and subscriptions, see [a panel instead](#a-panel-for-several-people).

The commands were run on Debian 12 with sing-box 1.14.12. Fields change between versions: when `sing-box check` complains, read the [documentation](https://sing-box.sagernet.org/configuration/) of the installed version, and do not guess.

## Rules

- **Only the server the user named.** Other servers in their SSH config or in an SSH tool are none of your business.
- **Look first, then ask.** Step 1 changes nothing. Tell the user what you found and what you will change, and go on when they agree.
- **Keep the way in.** Do not touch the SSH configuration, its port or its keys. Do not turn on a firewall that is off. Keep one session open while you change anything about the network.
- **Leave other services alone.** Do not stop, move or upgrade what already runs there. When the port is taken, ask for another one.
- **Secrets stay out of the chat.** The UUID, the private key and the node link are as good as passwords. Do not print them, and do not open the files that hold them. The commands below write them to files only root can read.
- **Your own connection may go through this server.** Then a restart cuts you off: say so before it.

## 1. Look

```bash
. /etc/os-release; echo "$PRETTY_NAME $(uname -m)"; id -u; systemctl is-system-running
ss -lntup | awk '{print $1, $5, $7}'                # what listens, and on which ports
command -v sing-box xray docker; ls -la /etc/sing-box 2>/dev/null
command -v ufw >/dev/null && ufw status; command -v firewall-cmd >/dev/null && firewall-cmd --state
timedatectl show -p NTPSynchronized
```

Stop and ask when sing-box is there already or `/etc/sing-box` holds a configuration: the steps below replace it. Offer to add an inbound to it instead.

Ask the user:

- the address clients connect to, an IP or a domain, and the port. 443 is the usual one.
- to open that TCP port in the console of their provider, when it has a firewall or security groups of its own. You cannot do that from the server.

Then choose the **site** that REALITY borrows its handshake from. Strangers who connect to the port see that site. It has to be somebody else's, speak TLS 1.3 and HTTP/2, answer without a redirect to another name, and be close to the server. A large one in the same region does. Check it from the server; both lines have to appear:

```bash
SITE=www.example.com
echo | timeout 8 openssl s_client -connect $SITE:443 -servername $SITE -tls1_3 -alpn h2 2>/dev/null | grep -E 'TLSv1.3|ALPN protocol: h2'
```

## 2. Install

From the official repository, on Debian and Ubuntu:

```bash
mkdir -p /etc/apt/keyrings
curl -fsSL https://sing-box.app/gpg.key -o /etc/apt/keyrings/sagernet.asc
chmod a+r /etc/apt/keyrings/sagernet.asc
cat > /etc/apt/sources.list.d/sagernet.sources <<'EOF'
Types: deb
URIs: https://deb.sagernet.org/
Suites: *
Components: *
Enabled: yes
Signed-By: /etc/apt/keyrings/sagernet.asc
EOF
apt-get update && apt-get install -y sing-box
sing-box version
```

Other systems are in the [installation guide](https://sing-box.sagernet.org/installation/package-manager/). Use the stable version.

**Do not start it yet.** The package comes with a sample `/etc/sing-box/config.json` that opens a proxy on port 8080 with a password everybody can read.

## 3. Configure and start

Fill in the first line and run all of it as root, in one go. It makes the secrets, checks the new configuration before it is used, keeps the old one, and goes back to that when the service does not start. It prints no secrets.

```bash
ADDRESS=203.0.113.10 PORT=443 SITE=www.example.com NAME=my-server

set -eu
umask 077
uuid=$(sing-box generate uuid)
pair=$(sing-box generate reality-keypair)
private=$(echo "$pair" | awk '/PrivateKey/ {print $2}')
public=$(echo "$pair" | awk '/PublicKey/ {print $2}')
short=$(sing-box generate rand --hex 8)
new=$(mktemp -d)
cat > "$new/config.json" <<EOF
{
  "log": { "level": "warn" },
  "inbounds": [
    {
      "type": "vless",
      "tag": "vless-in",
      "listen": "::",
      "listen_port": $PORT,
      "users": [{ "name": "me", "uuid": "$uuid", "flow": "xtls-rprx-vision" }],
      "tls": {
        "enabled": true,
        "server_name": "$SITE",
        "reality": {
          "enabled": true,
          "handshake": { "server": "$SITE", "server_port": 443 },
          "private_key": "$private",
          "short_id": ["$short"]
        }
      }
    }
  ],
  "outbounds": [{ "type": "direct", "tag": "direct" }],
  "route": {
    "rules": [
      { "action": "resolve" },
      { "ip_is_private": true, "action": "reject" }
    ]
  }
}
EOF
sing-box check -c "$new/config.json"

backup=/root/sing-box-backup/$(date +%Y%m%d-%H%M%S)
mkdir -p "$backup"
cp -a /etc/sing-box/. "$backup/"
was=$(systemctl is-active sing-box || true)
install -o root -g sing-box -m 640 "$new/config.json" /etc/sing-box/config.json
rm -rf "$new"
systemctl restart sing-box || true
sleep 3
if systemctl is-active --quiet sing-box; then
  systemctl enable --quiet sing-box
  echo "vless://$uuid@$ADDRESS:$PORT?encryption=none&flow=xtls-rprx-vision&security=reality&sni=$SITE&fp=chrome&pbk=$public&sid=$short&type=tcp#$NAME" > /root/node.txt
  echo "running; the link is in /root/node.txt"
else
  rm -f /etc/sing-box/config.json   # there may have been none
  cp -a "$backup/." /etc/sing-box/
  if [ "$was" = active ]; then systemctl restart sing-box; else systemctl stop sing-box; fi
  echo "it did not start, and the configuration before is back"
  journalctl -u sing-box -n 20 --no-pager -o cat
fi
```

- An IPv6 address needs brackets in `ADDRESS`.
- The two rules keep whoever has the link from reaching the server itself and its private network.
- The service reads **every** `.json` file in `/etc/sing-box`. Keep copies elsewhere, as above, or they count too.

Only when a firewall is on already, open the port: `ufw allow $PORT/tcp`, or `firewall-cmd --permanent --add-port=$PORT/tcp && firewall-cmd --reload`.

Check from the server that it listens, and that strangers get the site and not an error:

```bash
ss -lntp | grep sing-box
curl -sS -o /dev/null -w '%{http_code}\n' --connect-to "$SITE:443:127.0.0.1:$PORT" "https://$SITE/"
```

## 4. Hand over the link

The user runs this in a terminal of their Mac, not you. The link goes to the clipboard and is shown nowhere:

```bash
ssh root@203.0.113.10 'cat /root/node.txt' | pbcopy
```

In Yunfan they open **Subscriptions** (订阅), choose **Add Subscription…** (添加订阅…) and then **Node links** (节点链接), paste and choose **Add** (添加). Then they start the kernel with the switch at the bottom left, if it is off, and select the node on the **Nodes** page (节点). The checks below need the kernel to run.

Afterwards `rm /root/node.txt`, when the user agrees. The server does not need it.

## 5. Check from the Mac

With **View only** (只能查看) in **Settings → Data & Tools → Command line and AI tools** (设置 → 数据和工具 → 命令行和 AI 工具), you can test it yourself:

```bash
yunfan test-delays          # delay_ms is 0 for a node that does not answer
yunfan check-services       # where it comes out, and which services take visitors from there
yunfan problems 20
```

When the node does not answer, go through this in order:

1. `systemctl status sing-box` and `journalctl -u sing-box -n 50` on the server.
2. From the Mac: `nc -vz -G 5 203.0.113.10 443`, with the port you chose. A timeout while the server listens means a firewall, most often that of the provider.
3. A connection that is made and then fails means that the two sides differ: the link is from before the configuration was changed, or the site is not the same.
4. The site no longer speaks TLS 1.3 with HTTP/2: repeat the check of step 1.

## Later

- **Upgrade**: back up `/etc/sing-box` as in step 3, `apt-get update && apt-get install --only-upgrade sing-box`, `sing-box check -C /etc/sing-box`, then restart. When it does not start, install the version before (`apt-get install sing-box=<version>`) and put the backup back.
- **Another port or site**: change it in the configuration, check, restart, and give the user a new link. For another port, tell them what to open at the provider first.
- **The link got out**: make a new UUID, and the old link stops working.
- **A second protocol**, for networks where this one is slow: Hysteria2 over UDP needs a domain and a certificate. Follow the documentation of the installed version, as the way to get certificates changed in 1.14. Do not turn off the verification of certificates in the client instead: anyone on the way could then read along.
- **Remove**: `systemctl disable --now sing-box && apt-get purge sing-box`, and the folder with the backups.

## A panel for several people

For family or friends, with a quota, an end date and a subscription link for each, a panel saves work. [CantaBox](https://github.com/KnifelfStudio/cantabox) runs sing-box behind a web page, in Docker: users, traffic, certificates, routing, backups, and subscriptions that Yunfan reads. It is GPL-3.0, has no connection with Yunfan, and is young: its first release is from December 2026. A page that is open to the internet is also one more thing to keep up to date. For one person, the steps above leave less to look after.

Its [guide](https://github.com/KnifelfStudio/cantabox/blob/main/docs/guide.md) has the installation. When you help with it:

- **Close the page before it starts.** It begins with `admin` / `admin` on port 9527, over HTTP and for everybody. In `compose.yaml`, add `PANEL_LISTEN: "127.0.0.1:9527"` to `environment`, and only then start it.
- The user opens it through SSH, with `ssh -L 9527:127.0.0.1:9527 root@203.0.113.10` and `http://127.0.0.1:9527/cantabox/`, and changes the name and the password. **You do not need them.**
- Creating inbounds, users and certificates takes a login, and an API token is not enough. Tell the user what to click and enter.
- Clients fetch their subscriptions from the port of the panel. While that is closed, use the node links of a user. To hand out subscriptions, the user first sets a domain with a certificate, a path of the panel nobody guesses, and two-factor login; then the port can be opened.
- Subscriptions for Clash leave out Naive and Snell. In Yunfan, add `?format=sing-box` to the address for all nodes.
