# 参与开发

欢迎提交 issue 和 pull request。较大的改动请先开 issue 说明想解决的问题，免得白做。安全问题按 [SECURITY.md](SECURITY.md) 私下报告。

代码结构和主要设计见[架构](docs/architecture.md)，界面规范见 [app/DESIGN.md](app/DESIGN.md)。使用 AI 编程工具时，它应遵守 [AGENTS.md](AGENTS.md)，提交前请自己看过并测试全部改动。

## 构建

需要：

- Apple 芯片的 Mac，macOS 14 或更高版本，已安装 Xcode 命令行工具（`xcode-select --install`）
- Rust 稳定版
- [NSH](https://nsh.dev/zh-CN/docs/) 0.12.0 或更高的 0.12 版本
- Python 3；运行扩展的测试还需要 Node.js

```bash
git clone https://github.com/myxiaoao/yunfan.git
cd yunfan
scripts/package.sh     # 生成 target/package/Yunfan.app，第一次要几分钟
scripts/install.sh     # 安装到“应用程序”；正在使用 TUN 时，网络没有恢复会换回旧版本
```

自己构建的应用没有隔离标记，可以直接打开。不要同时运行两个 `package.sh`，它们会写坏同一个包。

只改界面时，在 `app/` 中运行 `nsh run`，保存后立即看到变化。

> [!WARNING]
> `nsh run` 使用和已安装的云帆相同的数据目录。运行前先退出已安装的云帆，并在“设置 → 数据和工具 → 备份”中导出备份。

## 检查

提交前运行：

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets
cargo test --workspace
node --test extension
(cd app && nsh check && nsh test App.test.tsx)
```

这些检查只在本地运行。GitHub 上只在发布时打包，见[发布](docs/release.md)。

界面代码用 `npx prettier@3 --print-width 120 --write` 格式化。

改动内核的配置、规则或端口时，再用真实的内核测试。它在临时目录中运行，不影响正在使用的代理，但这些测试要分开运行：

```bash
cd app/ext/app-native
SING_BOX=/path/to/sing-box cargo test takes_each -- --ignored
SING_BOX=/path/to/sing-box cargo test leaves_a -- --ignored
SING_BOX=/path/to/sing-box cargo test takes_what -- --ignored
SING_BOX=/path/to/sing-box cargo test keeps_going -- --ignored
SING_BOX=/path/to/sing-box cargo test opens_sites -- --ignored
SING_BOX=/path/to/sing-box cargo test keeps_to_the -- --ignored
SING_BOX=/path/to/sing-box cargo test joins_a -- --ignored
# 改动内核的更新后运行：用一个旧版本启动，再下载最新版替换它
OLD_SING_BOX=/path/to/older/sing-box cargo test replaces_one -- --ignored
```

界面有明显变化时，用 `scripts/screenshots.py` 重新生成文档中的截图，中文和英文各一套，需要先 `brew install webp`。它使用虚构的数据，不读取本机的配置。

## 约定

- 代码注释用英文，文档用简体中文，界面有简体中文和英文。用户看到的文字要同时写两种：界面在 `app/locales/`，Rust 用 `tr!`，浏览器扩展在 `extension/_locales/`。使用指南、安装、局域网设备、命令行和 AI 工具、隐私和安全这几份文档也有两份，英文的文件名以 `.en.md` 结尾。README 有两份，默认的 `README.md` 是英文，`README.zh-CN.md` 是中文，改动时两份一起改。
- 提交信息的格式是 `type(scope): description`，正文逐行写明改了什么、为什么。
- 不要提交真实的订阅链接、节点、域名和 IP。测试用 `example.com`、`203.0.113.0/24` 这类保留的名称和地址。
- 参考其他项目时注意许可证，不要复制来源不明的代码。

提交的代码以 [GPL-3.0-or-later](LICENSE) 授权。
