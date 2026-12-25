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
| `app/ext/app-native/` | 界面调用的 Rust 模块。`src/js/` 定义接口，其余文件管理内核进程、数据文件和后台任务；`menu_bar.rs` 绘制菜单栏的图标和网速 |
| `core/` | 不依赖界面的部分：解析订阅、生成 sing-box 配置、规则、策略组、导入、测速 |
| `cli/` | `yunfan` 命令，包括 MCP 和 HTTP 服务 |
| `extension/` | 浏览器扩展 |
| `Casks/` | Homebrew 的安装定义 |
| `scripts/` | 打包、安装、发布和截图 |

## 从用户的配置到内核的配置

用户的配置在 `template.json`。它大体上是一份 sing-box 配置，另外带有云帆自己的键，例如规则的 `group`、`note`、`until` 和 `from`（从哪份配置导入，再导入时只替换它们），以及顶层的 `ports`、`devices`、`networks`、`rule_groups` 和 `paused_groups`。

每次修改后：

1. 读取模板，去掉停用的规则，加上模式、测速入口和控制接口。
2. `config::build` 把订阅的节点放进策略组，展开端口、局域网和设备的设置，去掉云帆自己的键。
3. 用 `sing-box check` 检查。内核不接受的节点会被跳过，其他错误则撤销这次修改。
4. 写入 `config.json`，让内核重新加载。配置没有变化就不通知内核。

没有 `template.json` 时使用应用自带的那份：`PROXY` 先用延迟最低的“自动选择”，局域网和国内直连。自带的规则集带有 `list` 键，由云帆在有节点后下载，在那之前内核把它们当作空的。一个节点都没有时，`config::build` 从策略组里去掉空的成员，所以默认直连而不是断网；只有节点的策略组仍然拒绝连接。还没有节点时导入的规则集也带有 `list` 键。

新增模板的键时，必须在 `config::build` 中去掉，否则内核会拒绝启动。

## 改规则为什么不断开连接

sing-box 重新加载配置时会断开全部连接。所以普通规则不写在配置里，而是放在 `rules/own-*.json` 这些本地规则集文件中，内核会自动读取文件的变化。

自己填写的规则集也一样，每个对应一个 `rules/set-*.json`。它在模板里是 `inline` 规则集，`rules` 是内核的写法，`text` 是用户写的原文，保留顺序和备注。只有一种情况要重新加载：DNS 分流用到的规则集第一次加入 IP 时，运行中的内核不接受，所以换一个文件名（`-ip.json`）。

去向相同的相邻规则共用一个文件。`core/src/slots.rs` 负责把规则放进现有的文件并保持顺序；放不下时才生成新配置，重新加载内核。

## 限速的端口

sing-box 没有限速功能。端口设置了限速时，由云帆监听这个端口，限速后转发到内核实际监听的另一个端口。见 `core/src/relay.rs`。

## TUN 拦截 IPv6

开启时给 TUN 加一个 IPv6 地址，并由 `config::build` 在所有规则之前加两条：私有地址直连，其余拒绝。必须在 `sniff` 之前，否则连接已经建立，软件不会改用 IPv4；还要设置 `no_drop`，否则拒绝次数多了以后内核不再回应，软件要等到超时。用户自己给 TUN 写了 IPv6 地址时不加。

## 内核进程

- 内核文件在数据目录中，从 sing-box 的发布页下载并核对 SHA-256。
- 使用 TUN 时，内核文件设置 setuid，以 root 身份运行；应用本身始终是普通权限。
- 内核意外退出会自动重启，5 分钟内连续退出 3 次后不再重启。
- 应用异常结束后，下次打开时会清理遗留的内核进程和系统代理。

## 数据目录

`~/Library/Application Support/io.github.myxiaoao.yunfan`：

| 文件 | 内容 |
| --- | --- |
| `template.json` | 规则、策略组和端口等 |
| `subscriptions.json` | 订阅和节点 |
| `settings.json`、`storage.json` | 设置、界面状态 |
| `system-proxy`、`system-dns.json` | 云帆改动系统代理和系统 DNS 期间的记录，用来恢复原来的设置 |
| `config.json`、`rules/`、`rule-sets/` | 生成的配置、规则文件和下载的规则集 |
| `backups/` | 自动备份 |
| `traffic.json`、`rule-hits.json`、`services.json` | 流量、命中次数、节点出口 |
| `app.log`、`kernel*.log`、`problems.log` | 云帆的日志、内核的日志、警告和错误 |
| `sing-box` | 内核 |
