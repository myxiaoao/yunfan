<div align="center">

<img src="docs/images/icon.png" width="128" alt="Yunfan icon">

# Yunfan 云帆

A proxy client for macOS on top of [sing-box](https://github.com/SagerNet/sing-box)

[简体中文](README.md) · English

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/nodes-dark.png">
  <img src="docs/images/nodes-light.png" alt="The nodes page: nodes by group with their delay, exit country and the services that work">
</picture>

> [!NOTE]
> The first version is not released yet, so the Homebrew commands and downloads below do not work until then. You can [build it from source](CONTRIBUTING.md#构建) now.

Yunfan comes without any nodes: bring your own subscription or node links. The interface and the other documents are in Simplified Chinese only for now.

## Features

- **Several subscriptions at once**: Clash and sing-box configs and share links. Their nodes go into one set of groups; nodes can be added by hand too.
- **Groups**: by hand, lowest delay or fastest download, with nodes picked by name, subscription or the country they were found to come out in.
- **Rules**: by domain, IP, port, program and rule set, in groups, with notes, hit counts, an off switch and rules that end by themselves. Changing plain rules closes no connection.
- **TUN or system proxy**: take the traffic of the whole Mac, or only of programs that follow the system's setting.
- **Connections**: which program goes where, by which rule and through which node, and traffic by day, node and program.
- **Node checks**: delay, exit country and city, and whether ChatGPT, Claude, Netflix and YouTube Premium accept visitors from there.
- **Ports with a way of their own**: each with an optional password, speed limit and rules, and a browser extension that ties one browser profile to one port.
- **Devices of the local network**: share the proxy, or act as their gateway, with a way for each device.
- **By network**: change the mode or the way at the office or at home, and back when you leave.
- **Import**: nodes, groups and rules from Clash, mihomo and Surge configs, and Surge modules.
- **Command line and AI tools**: the `yunfan` command, MCP and HTTP. Off by default.

## Install

Needs a Mac with Apple silicon and macOS 14 or later. Intel Macs are not supported yet.

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

Yunfan is not notarized by Apple, so macOS would refuse to open it. The cask removes the quarantine mark from the app as it installs it. If you would rather not have that, [build it yourself](CONTRIBUTING.md#构建).

On first launch:

1. Choose 显示窗口 (Show Window) in the menu bar icon, then 下载并安装 (Download and Install) in the sidebar to get the sing-box kernel.
2. Add a subscription on the 订阅 (Subscriptions) page.
3. Turn on the switch at the top left.
4. Turn on TUN mode (needs an administrator's password) or the system proxy in 设置 → 网络 (Settings → Network).

## Security and privacy

Yunfan collects nothing and has no server. [docs/privacy.md](docs/privacy.md) lists every service it contacts. Report vulnerabilities as [SECURITY.md](SECURITY.md) says, not in a public issue.

## License

[GPL-3.0-or-later](LICENSE). The licenses of the software built into the app are in `Yunfan.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`. sing-box is downloaded from its own releases and is not part of the app.
