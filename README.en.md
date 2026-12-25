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

For people on a Mac who have several subscriptions and need different programs and browsers to come out in different places, always. Yunfan comes without any nodes: bring your own subscription or node links. The interface and the other documents are in Simplified Chinese only for now.

## What is different

- **A fixed way that is gone refuses connections** and never takes another one quietly. Each port has one way, and the browser extension ties one browser profile to one port. It can also open pages only from one country.
- **Changing plain rules closes no connection**: downloads, calls and SSH go on.
- **AI tools do only what you allow**: nothing, look, or look and switch. Off by default. They cannot read subscription addresses or passwords, and can show a change before they make it.

## All features

- **Subscriptions**: Clash and sing-box configs and share links. Their nodes go into one set of groups; nodes can be added by hand too.
- **Groups**: by hand, lowest delay or fastest download, with nodes picked by name, subscription or the country they were found to come out in.
- **Rules**: by domain, IP, port, program and rule set, in groups, with notes, hit counts, an off switch and rules that end by themselves. Mainland China goes directly by default.
- **TUN or system proxy**: take the IPv4 traffic of the whole Mac, or only of programs that follow the system's setting.
- **Connections**: which program goes where, by which rule and through which node, and traffic by day, node and program.
- **Node checks**: delay, exit country and city, and whether ChatGPT, Claude, Netflix and YouTube Premium accept visitors from there.
- **By network**: change the mode or the way at the office or at home, and back when you leave.
- **Import**: nodes, groups and rules from Clash, mihomo and Surge configs, and the rules of Surge modules.
- **Command line and AI tools**: the `yunfan` command, MCP and HTTP.
- **Experimental**: share the proxy with devices of the local network or act as their gateway, with a way for each device; speed limits for ports.

Not planned for now: decrypting HTTPS (scripts and rewrites of Surge modules are left out), override scripts and a config editor, cloud sync (use an exported backup), Intel Macs.

## Install

Needs a Mac with Apple silicon and macOS 14 or later. This is an early version for people who are at home in a terminal.

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

Yunfan is not notarized by Apple, so macOS would refuse to open it. The cask removes the quarantine mark from the app as it installs it. If you would rather not have that, [build it yourself](CONTRIBUTING.md#构建).

On first launch the window opens, and its main button takes you from step to step:

1. 下载并安装 (Download and Install) gets the sing-box kernel.
2. 添加订阅… (Add a Subscription), or paste node links.
3. 启动 (Start). It uses the node with the lowest delay, and goes directly to sites in mainland China.
4. Choose 系统代理 (System Proxy), or TUN 模式 (TUN Mode), which needs an administrator's password.

Yunfan lives in the menu bar and has no icon in the Dock.

## Security and privacy

Yunfan collects nothing and has no server. [docs/privacy.md](docs/privacy.md) lists every service it contacts. Report vulnerabilities as [SECURITY.md](SECURITY.md) says, not in a public issue.

## License

[GPL-3.0-or-later](LICENSE). The licenses of the software built into the app are in `Yunfan.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`. sing-box is downloaded from its own releases and is not part of the app.
