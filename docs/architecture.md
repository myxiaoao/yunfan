# 架构

```text
┌─────────────── Yunfan.app ───────────────┐
│ app/src        界面和菜单栏（TSX）        │
│    │ 调用 app-native                      │      ┌──────────────┐
│ app-native     进程、文件和内核的状态      │─────▶│ sing-box     │──▶ 节点
│    │ 调用 core                            │ 控制 │ （独立进程） │
│ core           解析、生成配置、规则       │◀─────│              │◀── 软件、TUN
└────▲─────────────────────────────────────┘ 接口 └──────────────┘
     │ agent.sock
  cli  yunfan 命令、MCP、HTTP
```

| 目录 | 内容 |
| --- | --- |
| `app/` | [NSH](https://github.com/longbridge/nsh) 应用。`src/` 是界面，`src/ui/` 是控件，规范见 [app/DESIGN.md](../app/DESIGN.md) |
| `app/ext/app-native/` | 界面调用的 Rust 模块。`src/js/` 定义接口，其余文件管理内核进程、数据文件和后台任务；`kernel.rs` 管内核的启停和状态，`kernel/` 里依次是生成和重新加载配置（`setup.rs`）、节点（`nodes.rs`）、节点的测试（`probe.rs`）、连接（`connections.rs`）和网络检查（`checks.rs`）；`menu_bar.rs` 绘制菜单栏的图标和网速 |
| `core/` | 不依赖界面的部分：解析订阅、生成 sing-box 配置、规则、策略组、导入、测速 |
| `cli/` | `yunfan` 命令，包括 MCP 和 HTTP 服务 |
| `extension/` | 浏览器扩展 |
| `Casks/` | Homebrew 的安装定义 |
| `scripts/` | 打包、安装、发布和截图 |

## 从用户的配置到内核的配置

用户的配置在 `template.json`。它大体上是一份 sing-box 配置，另外带有云帆自己的键，例如规则的 `group`、`note`、`until` 和 `from`（从哪份配置导入，再导入时只替换它们），以及顶层的 `ports`、`devices`、`networks`、`rule_groups`、`paused_groups` 和 `names`（自定义域名解析的原文，由 `core/src/names.rs` 展开成 DNS 规则）。

每次修改后：

1. `app-native` 读取模板，收集设置和这台 Mac 的情况（地址、路由器、节点的出口等），交给 `core/src/draft.rs`。
2. `draft.rs` 去掉停用的规则，加上模式、测速入口和控制接口，再由 `config::build` 把订阅的节点放进策略组，展开端口、局域网和设备的设置，去掉云帆自己的键。这些步骤有先后顺序，都写在 `draft.rs` 里，由 `core/tests/draft.rs` 检查。
3. 用 `sing-box check` 检查。内核不接受的节点会被跳过，其他错误则撤销这次修改。
4. 写入 `config.json`，让内核重新加载。配置没有变化就不通知内核。
5. 从内核日志确认结果：成功、拒绝新配置，或在启动时退出。后两种都换回原来的配置和规则文件，内核已退出的重新启动，再撤销这次修改。

一份配置带来的信息（节点、规则、策略组、端口等）放在 `app-native` 中 `kernel.rs` 的 `Active` 里，整体替换，不会一半新一半旧。内核按节点在配置中的位置测试，`probe.rs` 把它换成节点的名称；配置换过以后，之前的测试不再给出结果。

内核按名称记住每个策略组选了什么。改名或让策略组加入节点以后，由 `kernel::apply_choosing` 重新选择原来的成员；内核没有运行时，先记在 `choices.json`，下次启动后再选；从订阅里消失的节点不处理，它回来时内核会自己选回去。

已经到期的临时规则不进入生成的配置，不等清理。

链式节点存在手动添加的节点里，只记两个节点的名称（`core/src/chain.rs`），生成配置时才复制落地节点并加上 `detour`。订阅自带的链式节点保存完整的配置，`detour` 里是同一个订阅中入口节点的名称，生成配置时换成它的 tag。经过 ShadowTLS 的节点带有 `shadow_tls` 键：对内核来说那是另一个出站，由 `config::build` 展开，放在所有节点和策略组之后，不会成为单独的节点。从其他软件导入的策略组，原来把某个节点排在最前面的，用 `nodes.first` 记下，生成配置时排在最前。锁定的策略组带有 `locked` 键：`config::build` 去掉它通往直连的成员，`rules::add_modes` 让全局和直连模式的规则跳过走到这里的条件，所以这些规则改动时内核会重新加载。

没有 `template.json` 时使用应用自带的那份：`PROXY` 先用延迟最低的“自动选择”，局域网和国内直连。自带的规则集带有 `list` 键，由云帆在有节点后下载，在那之前内核把它们当作空的。一个节点都没有时，`config::build` 从策略组里去掉空的成员，所以默认直连而不是断网；只有节点的策略组仍然拒绝连接。还没有节点时导入的规则集也带有 `list` 键。

新增模板的键时，必须在 `config::build` 中去掉，否则内核会拒绝启动。

## 改规则为什么不断开连接

sing-box 重新加载配置时会断开全部连接。所以普通规则不写在配置里，而是放在 `rules/own-*.json` 这些本地规则集文件中，内核会自动读取文件的变化。

自己填写的规则集也一样，每个对应一个 `rules/set-*.json`。它在模板里是 `inline` 规则集，`rules` 是内核的写法，`text` 是用户写的原文，保留顺序和备注。只有一种情况要重新加载：DNS 分流用到的规则集第一次加入 IP 时，运行中的内核不接受，所以换一个文件名（`-ip.json`）。

去向相同的相邻规则共用一个文件。`core/src/slots.rs` 负责把规则放进现有的文件并保持顺序；放不下时才生成新配置，重新加载内核。

## 限速的端口

sing-box 没有限速功能。端口设置了限速时，由云帆监听这个端口，限速后转发到内核实际监听的另一个端口。见 `core/src/relay.rs`。

## 其他设备访问本机

开启局域网共享或网关时，`lan::keep_out` 让其他设备不能经过内核访问这台电脑自己的服务：目标是回环地址的直接拒绝，域名则在走到直连的规则之前先解析一次，得到回环地址的也拒绝。这些规则只对其他设备的连接有效，不影响本机。策略组手动选了直连时，生成配置时无法知道，这时不解析域名。

## TUN 拦截 IPv6

开启时给 TUN 加一个 IPv6 地址，并由 `config::build` 在所有规则之前加两条：私有地址直连，其余拒绝。必须在 `sniff` 之前，否则连接已经建立，软件不会改用 IPv4；还要设置 `no_drop`，否则拒绝次数多了以后内核不再回应，软件要等到超时。用户自己给 TUN 写了 IPv6 地址时不加。

## 内核进程

- 内核文件在数据目录中，从 sing-box 的发布页下载并核对 SHA-256。只使用 `core/src/update.rs` 中 `TESTED` 这个系列的版本，换系列前要跑一遍需要真实内核的测试。
- 更新时，原来的内核留到新内核启动成功。更新中断的，下次打开时换回。
- 使用 TUN 时，内核文件设置 setuid，以 root 身份运行；应用本身始终是普通权限。
- 内核意外退出会自动重启，5 分钟内连续退出 3 次后不再重启。
- 应用异常结束后，下次打开时会清理遗留的内核进程和系统代理。
- 同时只运行一个云帆，否则后打开的会把前一个的内核当作遗留的结束掉。打开时先锁住 `app.lock`（`core/src/claim.rs`），锁不住就让已经运行的那个显示窗口，自己退出。

## 应用的更新

有没有新版本由 `core/src/update.rs` 查询，它依次试系统代理、正在运行的内核和直连。下载、核对和替换用 `nsh/updater`，来源写在 `nsh.json` 的 `updater` 里，读取最新 Release 中的 `latest.json`。替换后和“重启云帆”走同一条路（`app/src/relaunch.ts`）：先记下内核是否在运行、窗口是否打开，重新打开后照旧。替换之前，云帆先把自己复制到数据目录的 `app-update/`（APFS 上不占空间），并从这份副本里启动 `yunfan guard-update`：新版本 90 秒内没有报告“已打开”，就换回副本并重新打开，由原来的版本告诉用户（`core/src/guard.rs`）。NSH 自己打的更新包缺少 `yunfan` 命令和浏览器扩展，所以由 `scripts/release.sh` 重新打包。

## 系统代理和系统 DNS

`core/src/takeover.rs` 在改动前，把每个网络服务原来的设置写进文件，全部还原后才删除。用户在这期间改过的不动；暂时不在的网络服务（例如拔掉的网卡）留着记录，以后再还原。

内核停止时，系统会从公共 DNS 得到并缓存被污染的结果，TUN 恢复后仍在使用。清除缓存需要管理员权限，但改动正在使用的网络服务的 DNS 也有同样的效果，所以 TUN 每次启动后短暂改动它（`system_dns::forget`），原来的值同样先写进文件。

退出应用时不能等，由应用附带的 `yunfan` 命令在后台还原。它和立即重新打开的云帆用文件锁和进程号区分先后，不会互相覆盖。

## 语言

界面的文字在 `app/locales/`，用 NSH 的 `t()` 读取，切换后立即更新。Rust 里的报错、日志和 AI 工具看到的说明用 `core/src/language.rs` 的 `tr!`，两种语言写在同一处，参数在编译时检查。两边用同样的规则决定语言：`settings.json` 里的选择，没有选择时是 macOS 首选语言里第一个支持的，都不支持时用英文。`yunfan` 命令也一样。

日志按写入时的语言保存，不会翻译以前的内容。

## 数据目录

`~/Library/Application Support/io.github.myxiaoao.yunfan`：

| 文件 | 内容 |
| --- | --- |
| `template.json` | 规则、策略组和端口等 |
| `subscriptions.json` | 订阅和节点 |
| `settings.json`、`storage.json` | 设置、界面状态 |
| `system-proxy`、`system-dns.json`、`system-network.lock` | 云帆改动系统代理和系统 DNS 期间的记录，用来恢复原来的设置 |
| `*.broken-*` | 从备份恢复时，移开的损坏文件 |
| `choices.json` | 每个策略组上次选了什么，用来在改名后找回 |
| `config.json`、`rules/`、`rule-sets/` | 生成的配置、规则文件和下载的规则集 |
| `backups/` | 自动备份 |
| `app-update/`、`app-update.failed` | 更新云帆期间，原来版本的副本；没有打开的那个版本 |
| `webdav.json` | WebDAV 备份的网址、用户名和密码，以及上次备份的结果；不进入备份 |
| `traffic.json`、`rule-hits.json`、`services.json` | 流量、命中次数、节点出口 |
| `app.log`、`kernel*.log`、`problems.log` | 云帆的日志、内核的日志、警告和错误 |
| `network.json` | 按网络切换改过什么，用来在离开后恢复 |
| `cache.db` | 内核的缓存：假 IP 等 |
| `kernel.pid`、`app.lock`、`agent.sock` | 内核的进程号、只运行一个云帆的锁、`yunfan` 命令连接的接口 |
| `sing-box` | 内核 |
