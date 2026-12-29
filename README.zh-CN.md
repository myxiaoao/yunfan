<div align="center">

<img src="docs/images/icon.png" width="128" alt="云帆的图标">

# 云帆 Yunfan

macOS 上的代理客户端，使用 [sing-box](https://github.com/SagerNet/sing-box) 内核

长风破浪会有时，直挂云帆济沧海。

[![打包状态](https://img.shields.io/github/actions/workflow/status/myxiaoao/yunfan/release.yml?branch=main&label=package&logo=github)](https://github.com/myxiaoao/yunfan/actions/workflows/release.yml)
[![最新版本](https://img.shields.io/github/v/release/myxiaoao/yunfan?label=stable)](https://github.com/myxiaoao/yunfan/releases/latest)
[![下载次数](https://img.shields.io/github/downloads/myxiaoao/yunfan/total)](https://github.com/myxiaoao/yunfan/releases)
[![macOS 14 或更高版本](https://img.shields.io/badge/macOS-14%2B-blue?logo=apple)](docs/install.md)
[![sing-box 1.14](https://img.shields.io/badge/sing--box-1.14-blue)](https://github.com/SagerNet/sing-box)
[![许可证：GPL-3.0](https://img.shields.io/github/license/myxiaoao/yunfan)](LICENSE)

[English](README.md) · 简体中文

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.webp">
  <img src="docs/images/overview-light.webp" alt="总览：流量走的线路、最近一分钟的网速和今天的流量">
</picture>

给有多个订阅、需要让不同的软件和浏览器固定走不同地区的 Mac 用户。云帆本身不提供节点，需要自备订阅或节点链接。界面有简体中文和英文。

## 特点

- **固定的线路断了就拒绝连接，不悄悄改走别处。** 一个端口走一条线路，附带的浏览器扩展让一个浏览器 Profile 只走一个端口，还可以限定只从某个国家打开网页。
- **改规则不断开连接。** 正在下载、开会或连着 SSH 时，也可以放心调整普通规则。
- **AI 工具只能做你允许的事。** 分为关闭、只能查看、可以查看和切换三档，默认关闭；读不到订阅链接和密码；成批修改规则时先列出清单，由你在云帆里确认，之后还能撤销。

## 全部功能

- **订阅**：Clash 配置、sing-box 配置、分享链接和二维码。所有订阅的节点合并到同一套策略组，也可以手动添加节点，或把节点显示成二维码，用手机扫描。
- **策略组**：手动选择、延迟最低或下载最快。可以按名称、订阅和实测的出口国家挑选节点。
- **规则**：按域名、IP、端口、软件和规则集分流，可以分组、备注、停用和查看命中次数。临时规则到期后自动删除。装好就带常用规则：国内直连，拦截广告，AI、YouTube、Telegram 等服务可以各选节点。
- **接管流量**：TUN 模式接管整台电脑的流量，也可以只设置系统代理。
- **看清每个连接**：哪个软件、访问哪里、命中哪条规则、走哪个节点，以及按天、节点、软件和网站统计的流量。
- **节点检测**：测延迟，检查节点实际的出口国家、城市，以及那里能否使用 ChatGPT、Claude、Netflix、TikTok 和 YouTube Premium。
- **按网络切换**：到公司或回家时自动换模式和线路，离开后恢复。
- **导入配置**：从 Clash、mihomo 和 Surge 的配置中导入节点、策略组和规则，也能导入 Surge 模块里的规则。
- **备份**：修改前自动保存，也可以导出成文件，用密码加密，或定时加密存到自己的 WebDAV 服务器。
- **命令行和 AI 工具**：用 `yunfan` 命令、MCP 或 HTTP 查看和操作。
- **实验功能**：让手机、电视和游戏机使用这台电脑的代理，或把它当作网关，并给每台设备单独指定线路；给端口限速。

目前不做：解密 HTTPS（所以 Surge 模块里的脚本和重写不会导入）、覆写脚本和配置文件编辑器、多台电脑实时同步（换电脑时用备份）、Intel Mac。

## 安装

需要 Apple 芯片的 Mac 和 macOS 14 或更高版本。现在是早期版本，适合熟悉终端的用户。

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

云帆没有经过 Apple 公证，macOS 默认会拒绝打开。上面的命令会在安装时自动处理；手动下载的，按[安装说明](docs/install.md#手动安装)处理。

第一次打开时会显示窗口，按页面上的按钮一步步做：

1. **下载并安装** sing-box 内核。
2. **添加订阅…**，或粘贴节点链接。
3. **启动**。默认自动使用延迟最低的节点，国内网站直连，广告会被拦截。
4. 选择**系统代理**，或 **TUN 模式**（需要管理员密码）。

左侧显示绿色的“运行中”，并且能打开原来打不开的网站，就完成了。云帆在菜单栏，没有 Dock 图标，以后从那里打开窗口。

详细步骤和卸载方法见[安装说明](docs/install.md)。

### 让 Claude Code 等 agent 帮忙

安装、配置，或从 Clash、mihomo、Surge 等软件迁移，可以交给 Claude Code、Codex 这类能运行命令的 agent。把下面这段发给它：

```text
帮我在这台 Mac 上安装并设置云帆（macOS 代理客户端）。
我现在用的代理软件是：（写上名称；没有就写“没有”，有的话一起迁移过来）
先读 https://raw.githubusercontent.com/myxiaoao/yunfan/main/docs/agent-setup.md ，按里面的步骤做。
需要我在云帆里操作时，告诉我点哪里；会断网的步骤先问我。
```

- 它能做的：检查系统，用 Homebrew 安装，找到旧软件的配置文件在哪里，装好后检查网络，按你的要求添加和整理规则。
- 要你自己做的：填写订阅链接，在预览里确认导入，启动，输入管理员密码。**不要把订阅链接和配置文件的内容发给它**，在云帆里填写或选择文件就行。
- 要它帮忙看节点、改规则，先在“设置 → 数据和工具 → 命令行和 AI 工具”中允许。默认是关闭的，用完可以关掉，见[命令行和 AI 工具](docs/agent.md)。

### 让 agent 配置服务端

还没有节点，手里有一台自己的 VPS，也可以让它在上面装好 sing-box。先在云服务商的后台放行 TCP 443，再把下面这段发给它：

```text
帮我在我的服务器上配置 sing-box 服务端，只有我自己用。
服务器：（写上 SSH 名称或地址，要能直接登录）
先读 https://raw.githubusercontent.com/myxiaoao/yunfan/main/docs/server-setup.md ，按里面的步骤做。
先只查看，把计划告诉我，我同意后再改。节点链接和密钥不要显示在对话里。
```

- 它会装官方的 sing-box，用 VLESS + REALITY，不需要域名和证书。改之前备份，启动不了就换回原来的配置。
- 要你自己做的：放行端口，把节点链接复制到剪贴板，粘贴到云帆的“添加订阅…”。
- 要分给家人朋友，需要配额、到期时间和各自的订阅，可以用 [CantaBox](https://github.com/KnifelfStudio/cantabox)：它是 sing-box 的网页管理面板，用 Docker 部署，和云帆没有关系。安装时先只对本机开放，改掉默认密码再使用，见[说明](docs/server-setup.md#a-panel-for-several-people)。

## 界面

| 节点 | 规则 |
| --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/nodes-dark.webp"><img src="docs/images/nodes-light.webp" alt="节点页"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/rules-dark.webp"><img src="docs/images/rules-light.webp" alt="规则页"></picture> |

截图中的节点和数据都是虚构的。

## 文档

| 文档 | 内容 |
| --- | --- |
| [安装](docs/install.md) | 安装、更新、手动放置内核、卸载 |
| [使用指南](docs/guide.md) | 订阅、节点、规则、端口、备份和常见问题 |
| [局域网设备](docs/lan.md) | 共享代理、作为网关、按设备分流（实验） |
| [命令行和 AI 工具](docs/agent.md) | `yunfan` 命令、MCP 和 HTTP |
| [配置服务端](docs/server-setup.md) | 给 agent 看的步骤：在自己的服务器上装 sing-box（英文） |
| [浏览器扩展](extension/README.md) | 让一个浏览器 Profile 固定走一条线路 |
| [隐私](docs/privacy.md) | 云帆会连接哪些服务、在本机保存什么 |
| [架构](docs/architecture.md) | 代码结构和主要设计 |
| [参与开发](CONTRIBUTING.md) | 构建、测试和提交 |
| [更新日志](CHANGELOG.md) | 每个版本的变化 |

安全问题请按 [SECURITY.md](SECURITY.md) 报告，不要公开提 issue。

## 使用须知

请遵守所在地的法律和网络服务的条款。云帆按原样提供，不附带任何担保。

## 致谢

- [sing-box](https://github.com/SagerNet/sing-box)：代理内核，由云帆从官方发布页下载，不包含在安装包里
- [NSH](https://github.com/longbridge/nsh)：界面框架
- [Linker](https://github.com/chenhg5/linker)：借鉴思路
- [Lucide](https://lucide.dev)：图标
- [meta-rules-dat](https://github.com/MetaCubeX/meta-rules-dat)：添加规则集时默认使用的数据

## 许可证

[GPL-3.0-or-later](LICENSE)。安装包里用到的其他软件的许可证，在 `Yunfan.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`。
