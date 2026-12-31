# 云帆：给 AI 编程工具的说明

macOS 上的 sing-box 代理客户端。界面是 NSH（TSX），其余是 Rust。

先看这些，不要凭猜测改：

- 代码结构、配置怎样生成：[docs/architecture.md](docs/architecture.md)
- 构建、检查和提交约定：[CONTRIBUTING.md](CONTRIBUTING.md)
- 改界面前必读：[app/DESIGN.md](app/DESIGN.md)
- NSH 版本较新，接口以 `app/.nsh/types/` 中的类型（在 `app/` 运行一次 `nsh check` 后生成）和 [官方文档](https://nsh.dev/zh-CN/docs/) 为准。`.mcp.json` 里的 `nsh-preview` 可以查文档。

## 不要影响正在使用的代理

开发者的电脑很可能正通过已安装的云帆上网，内核以 root 身份运行。

- 不要用正在运行的内核、它的端口或 `~/Library/Application Support/io.github.myxiaoao.yunfan` 做试验。需要真实内核时，用 CONTRIBUTING.md 中的 `--ignored` 测试，它们在临时目录里运行。
- 不要对 `App.tsx` 或 `src/Preview.tsx` 运行 `nsh test --target macos`，那会调用真实的原生模块。要看界面效果，用 `scripts/screenshots.py`，或照它的做法另写截图。
- `nsh run` 和 `scripts/install.sh` 会影响已安装的云帆，运行前先得到同意。
- 不要读取或输出数据目录中的订阅链接、密码和访问记录。

## 容易出错的地方

- 给 `template.json` 增加云帆自己的键时，必须在 `core/src/config.rs` 的 `build` 中去掉，否则内核拒绝启动。把它加进 `core/tests/draft.rs` 的模板和键的列表，测试会检查。顶层的键还要加进 `core/src/backup.rs` 的 `KEYS`，否则用户自己的备份在另一台电脑上会被拒绝，同一个文件里的测试会检查。
- 新增设置时，在 `app-native` 的 `settings.rs` 里归类：能进备份的加进 `PREFERENCES`，其余的加进测试里的列表。改动后要跟着做的事写在同一个文件的 `follow` 里，不写在 `js/` 里，这样恢复备份时也会做。
- `sing-box check` 查不出端口被占用这类启动时才有的问题。规则引用了不存在的规则集由 `config::build` 拦下。改动 `kernel.rs`、`kernel/setup.rs` 的重新加载或回滚后，要运行 `keeps_going`。
- 普通规则在 `rules/own-*.json` 中，自己填写的规则集在 `rules/set-*.json` 中，修改它们不应重新加载内核。改动 `core/src/slots.rs` 后，要运行 `core/tests/slots.rs` 和 `takes_each`。
- 改动自带的 `template.json` 后，要运行 `takes_what`：新用户在规则集下载之前就要能启动。
- 内核不是 root 时查不到连接所属的软件，按软件的规则不生效，测试里也一样。
- 改动 `core/src/names.rs` 或 `core/src/visit.rs` 后，要运行 `opens_sites`。
- 改动 `core/src/chain.rs`，或锁定策略组（`groups::lock`、`rules::add_modes`）后，要运行 `keeps_to_the`。
- 改动 `core/src/tailscale.rs` 后，要运行 `joins_a`。除了用户开放的端口、共享的网段和出口，拒绝来自 `TAILSCALE` 的连接的规则不能去掉或移后：内核会把它们接到只对本机开放的服务上。打开共享网段或出口时，仍要先拒绝目标是本机 IP 的连接。
- 官方 sing-box 没有限速，限速在 `core/src/relay.rs` 中实现。
- `takes_each`、`leaves_a`、`takes_what`、`keeps_going`、`opens_sites`、`keeps_to_the` 和 `joins_a` 七个测试共用全局状态，要分开运行。
- 测速、检测节点用 `kernel::probe`，只传节点的名称。它知道节点的位置，配置换过后不给结果。
- 界面的测试和文档截图共用 `app/stand-in.ts` 代替 Rust。Rust 的接口改动后，`nsh check` 会指出这里要跟着改的地方。
- 一个操作牵涉订阅、规则、规则集、出口中的几样时，界面用 `subscriptions.ts` 的 `reloadAll` 重新读取。
- 不要同时运行两个 `scripts/package.sh`。

## 写法

- 简单直接，只改和任务有关的地方，先复用已有的代码。
- 注释用英文，写原因，不复述代码。文档用简体中文，用词以 `app/DESIGN.md` 为准；有 `.en.md` 的，两份一起改。
- 用户看到的文字都要有中文和英文：界面写在 `app/locales/`，用 `t()`；Rust 用 `tr!("中文", "English")`，扩展写在 `extension/_locales/`。不要在代码里比较这些文字，非比较不可时两种语言都要认得。
- 颜色、圆角、字号和动效只写在 `app/src/ui/`，页面只写布局。
- 不依赖界面的逻辑放在 `core/`，并写测试；`app-native` 只管进程、文件和接口。
- 测试数据用 `example.com`、`203.0.113.0/24` 这类保留的名称和地址，不要写入真实的订阅、节点、域名和 IP。

## 完成之前

运行 CONTRIBUTING.md 中的[检查](CONTRIBUTING.md#检查)，如实说明没有通过或没有运行的项目。功能有变化时，同时更新 `docs/` 和 `CHANGELOG.md`。

没有得到明确要求时，不要推送、打 tag、发布或修改仓库设置。
