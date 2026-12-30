<div align="center">

<img src="docs/images/icon.png" width="128" alt="Yunfan icon">

# Yunfan 云帆

A proxy client for macOS, built on the [sing-box](https://github.com/SagerNet/sing-box) kernel

*Yunfan* means “cloud sail”, after a line by the poet Li Bai:<br>
“I will hoist my cloud-white sail and cross the boundless sea.”

[![Packaging status](https://img.shields.io/github/actions/workflow/status/myxiaoao/yunfan/release.yml?branch=main&label=package&logo=github)](https://github.com/myxiaoao/yunfan/actions/workflows/release.yml)
[![Latest release](https://img.shields.io/github/v/release/myxiaoao/yunfan?label=stable)](https://github.com/myxiaoao/yunfan/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/myxiaoao/yunfan/total)](https://github.com/myxiaoao/yunfan/releases)
[![macOS 14 or later](https://img.shields.io/badge/macOS-14%2B-blue?logo=apple)](docs/install.en.md)
[![sing-box 1.14](https://img.shields.io/badge/sing--box-1.14-blue)](https://github.com/SagerNet/sing-box)
[![License: GPL-3.0](https://img.shields.io/github/license/myxiaoao/yunfan)](LICENSE)

English · [简体中文](README.zh-CN.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/overview-dark.webp">
  <img src="docs/images/en/overview-light.webp" alt="The Overview: the route the traffic takes, the speed of the last minute, and today’s traffic">
</picture>

Yunfan is for Mac users who have several subscriptions and need different apps and browsers to always exit in different regions. It does not provide any nodes: bring your own subscription or node links. The interface is in English and Simplified Chinese.

## Highlights

- **If a fixed route goes down, connections are refused, never silently rerouted.** Each port follows one route. The bundled browser extension ties a browser profile to a single port, and can restrict pages to a specific exit country.
- **Changing rules does not drop connections.** You can adjust ordinary rules in the middle of a download, a call or an SSH session.
- **AI tools can only do what you allow.** Access is off by default, and can be set to view only, or view and switch. They cannot read subscription links or passwords. When they want to change several rules at once, you get a list to confirm in Yunfan, and can undo it afterwards.

## Features

- **Subscriptions**: Clash configs, sing-box configs, share links and QR codes. Nodes from all subscriptions are merged into one set of policy groups, and you can add nodes by hand, or show one as a QR code for a phone.
- **Policy groups**: manual selection, lowest delay or fastest download. Pick nodes by name, subscription or measured exit country.
- **Rules**: route by domain, IP, port, app or rule set. Rules can be grouped, annotated and disabled, and show how often they match. Temporary rules delete themselves when they expire. It comes with the usual rules: mainland China connects directly, ads are blocked, and AI, YouTube, Telegram and other services can each have a node of their own.
- **Traffic capture**: TUN mode takes over the traffic of the whole Mac, or you can set just the system proxy.
- **Connection details**: which app is connecting, where to, which rule it matched and which node it uses, plus traffic statistics by day, node, app and site.
- **Node checks**: delay, the actual exit country and city, and whether ChatGPT, Claude, Netflix, TikTok and YouTube Premium are available from there.
- **Per-network settings**: switch the mode and route automatically at the office or at home, and restore them when you leave.
- **Import**: nodes, policy groups and rules from Clash, mihomo and Surge configs, and rules from Surge modules.
- **Backups**: made before each change, and exported to a file that a password can encrypt, or kept encrypted on your own WebDAV server.
- **Command line and AI tools**: view and control Yunfan with the `yunfan` command, MCP or HTTP.
- **Experimental**: reach the devices in your Tailscale network without its own app; share the proxy with phones, TVs and game consoles, or use the Mac as their gateway, with a separate route for each device; limit the speed of a port.

Not planned for now: HTTPS decryption (so scripts and rewrites in Surge modules are not imported), override scripts and a config file editor, live sync between Macs (use a backup to move to another one), and Intel Macs.

## Install

Requires a Mac with Apple silicon and macOS 14 or later. This is an early version, best suited to people who are comfortable with the terminal.

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

Yunfan is not notarized by Apple, so macOS refuses to open it by default. The commands above take care of this by removing the quarantine attribute during installation. If you download it manually, follow the [installation guide](docs/install.en.md#installing-by-hand).

A window opens on first launch. Follow its buttons step by step:

1. **Download and Install** the sing-box kernel.
2. **Add Subscription…**, or paste node links.
3. **Start**. By default, Yunfan uses the node with the lowest delay and connects directly to sites in mainland China.
4. Choose **System Proxy** or **TUN Mode…**, which needs an administrator password.

You are all set when the sidebar shows a green **Running** and you can open sites that were unreachable before. Yunfan lives in the menu bar and has no Dock icon; open its window from there.

See the [installation guide](docs/install.en.md) for detailed steps and how to uninstall.

### Let Claude Code or another agent help

An agent that can run commands, such as Claude Code or Codex, can help you install Yunfan, set it up, or move from Clash, mihomo, Surge and similar apps. Send it this:

```text
Install Yunfan, a proxy client for macOS, on this Mac and help me set it up.
The proxy app I use now: (its name, to move from it, or "none")
First read https://raw.githubusercontent.com/myxiaoao/yunfan/main/docs/agent-setup.md and follow its steps.
Tell me what to click when something has to be done in Yunfan, and ask me before anything that cuts the connection.
```

- It can check your Mac, install Yunfan with Homebrew, find where the config of the old app is, check the network afterwards, and add and tidy up rules as you ask.
- You enter subscription links, confirm the import after its preview, start the proxy and type the administrator password. **Do not send it subscription links or the contents of config files**; enter or choose them in Yunfan.
- To let it see nodes and change rules, allow it in “Settings → Data & Tools → Command line and AI tools”. This is off by default, and you can turn it off again afterwards. See [Command line and AI tools](docs/agent.en.md).

### Let an agent set up a server

If you have no nodes yet but a VPS of your own, an agent can set up sing-box there too. Open TCP port 443 in the console of your provider first, and send it this:

```text
Set up a sing-box server for me on my own server. I am the only one who uses it.
The server: (its SSH name or address; signing in has to work already)
First read https://raw.githubusercontent.com/myxiaoao/yunfan/main/docs/server-setup.md and follow its steps.
Only look around at first, tell me the plan, and change things when I agree. Do not show the node link or any keys in the chat.
```

- It installs the official sing-box with VLESS and REALITY, which needs no domain and no certificate. It keeps a backup, and goes back to it when the new configuration does not start.
- You open the port, copy the node link to the clipboard, and paste it under “Add Subscription…” in Yunfan.
- For family or friends, with a quota, an end date and a subscription for each, there is [CantaBox](https://github.com/KnifelfStudio/cantabox), a web panel for sing-box in Docker that has no connection with Yunfan. Keep it closed to the internet until its default password is changed; see [the steps](docs/server-setup.md#a-panel-for-several-people).

## Screenshots

| Nodes | Rules |
| --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/en/nodes-dark.webp"><img src="docs/images/en/nodes-light.webp" alt="The Nodes page"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/en/rules-dark.webp"><img src="docs/images/en/rules-light.webp" alt="The Rules page"></picture> |

The nodes and data in the screenshots are made up.

## Documentation

The architecture, contributing and changelog pages are in Simplified Chinese; the others are in English.

| Document | Contents |
| --- | --- |
| [Installation](docs/install.en.md) | Installing, updating, adding the kernel by hand, uninstalling |
| [User guide](docs/guide.en.md) | Subscriptions, nodes, rules, ports, backups and common problems |
| [LAN devices](docs/lan.en.md) | Sharing the proxy, acting as a gateway, routing by device (experimental) |
| [Command line and AI tools](docs/agent.en.md) | The `yunfan` command, MCP and HTTP |
| [Setting up a server](docs/server-setup.md) | Steps for an agent: sing-box on a server of your own |
| [Browser extension](extension/README.en.md) | Keeping a browser profile on one route |
| [Privacy](docs/privacy.en.md) | Which services Yunfan contacts and what it stores on your Mac |
| [Architecture](docs/architecture.md) | Code structure and main design decisions |
| [Contributing](CONTRIBUTING.md) | Building, testing and committing |
| [Changelog](CHANGELOG.md) | What changed in each version |

Please report security issues as described in [the security notes](SECURITY.en.md), not in a public issue.

## Terms of use

Follow the laws where you live and the terms of the services you use. Yunfan is provided as is, without any warranty.

## Acknowledgements

- [sing-box](https://github.com/SagerNet/sing-box): the proxy kernel. Yunfan downloads it from the official releases; it is not included in the app
- [NSH](https://github.com/longbridge/nsh): the UI framework
- [Lucide](https://lucide.dev): icons
- [meta-rules-dat](https://github.com/MetaCubeX/meta-rules-dat): the default source when adding rule sets

## License

[GPL-3.0-or-later](LICENSE). Licenses of other software included in the app are in `Yunfan.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`.
