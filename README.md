<div align="center">

<img src="docs/images/icon.png" width="128" alt="云帆的图标">

# 云帆 Yunfan

macOS 上的代理客户端，使用 [sing-box](https://github.com/SagerNet/sing-box) 内核

长风破浪会有时，直挂云帆济沧海。

简体中文 · [English](README.en.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/nodes-dark.png">
  <img src="docs/images/nodes-light.png" alt="节点页：按策略组列出节点，显示延迟、出口国家和可用的服务">
</picture>

> [!NOTE]
> 第一个版本还没有发布，下面的 Homebrew 命令和下载地址要等发布后才能用。现在可以[从源码构建](CONTRIBUTING.md#构建)。

云帆本身不提供节点，需要自备订阅或节点链接。界面目前只有简体中文。

## 功能

- **多个订阅一起用**：支持 Clash 配置、sing-box 配置和分享链接。所有订阅的节点合并到同一套策略组，也可以手动添加节点。
- **策略组**：手动选择、延迟最低或下载最快。可以按名称、订阅和实测的出口国家挑选节点。
- **规则**：按域名、IP、端口、软件和规则集分流，可以分组、备注、停用和查看命中次数。临时规则到期后自动删除。修改普通规则不会断开现有连接。
- **接管流量**：TUN 模式接管整台电脑，也可以只设置系统代理。
- **看清每个连接**：哪个软件、访问哪里、命中哪条规则、走哪个节点，以及按天、节点和软件统计的流量。
- **节点检测**：测延迟，检查节点实际的出口国家、城市，以及那里能否使用 ChatGPT、Claude、Netflix 和 YouTube Premium。
- **固定线路的端口**：每个端口走自己的线路，可以加密码、限速和单独的规则。附带浏览器扩展，让一个浏览器 Profile 只走一条线路。
- **局域网设备**：让手机、电视和游戏机使用这台电脑的代理，或把它当作网关，并给每台设备单独指定线路。
- **按网络切换**：到公司或回家时自动换模式和线路，离开后恢复。
- **导入配置**：从 Clash、mihomo 和 Surge 的配置中导入节点、策略组和规则，也能导入 Surge 模块。
- **命令行和 AI 工具**：用 `yunfan` 命令、MCP 或 HTTP 查看和操作，默认关闭。

## 安装

需要 Apple 芯片的 Mac 和 macOS 14 或更高版本。暂不支持 Intel Mac。

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

云帆没有经过 Apple 公证，macOS 默认会拒绝打开。上面的命令会在安装时自动处理；手动下载的，按[安装说明](docs/install.md#手动安装)处理。

第一次打开后：

1. 点托盘图标 →“显示窗口”，在左侧点“下载并安装”，下载 sing-box 内核。
2. 在“订阅”页添加订阅链接。
3. 打开左上角的开关。
4. 在“设置 → 网络”中开启 TUN 模式（需要管理员密码）或系统代理。

详细步骤和卸载方法见[安装说明](docs/install.md)。

## 界面

| 连接 | 规则 |
| --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/connections-dark.png"><img src="docs/images/connections-light.png" alt="连接页"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/rules-dark.png"><img src="docs/images/rules-light.png" alt="规则页"></picture> |

截图中的节点和数据都是虚构的。

## 文档

| 文档 | 内容 |
| --- | --- |
| [安装](docs/install.md) | 安装、更新、手动放置内核、卸载 |
| [使用指南](docs/guide.md) | 订阅、节点、规则、端口、备份和常见问题 |
| [局域网设备](docs/lan.md) | 共享代理、作为网关、按设备分流 |
| [命令行和 AI 工具](docs/agent.md) | `yunfan` 命令、MCP 和 HTTP |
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
- [Linker](https://github.com/chenhg5/linker)：不少功能的思路来自它
- [Lucide](https://lucide.dev)：图标
- [meta-rules-dat](https://github.com/MetaCubeX/meta-rules-dat)：添加规则集时默认使用的数据

## 许可证

[GPL-3.0-or-later](LICENSE)。安装包里用到的其他软件的许可证，在 `Yunfan.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`。
