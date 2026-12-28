# 命令行和 AI 工具

[English](agent.en.md) · 简体中文

云帆可以由终端命令 `yunfan` 和支持 MCP 的 AI 工具（例如 Claude Code）查看和操作。默认关闭。

要让 AI 工具帮忙安装，或从其他软件迁移，把 [agent-setup.md](agent-setup.md) 的地址发给它，见 [README](../README.zh-CN.md#让-claude-code-等-agent-帮忙)。

## 开启

1. 在“设置 → 数据和工具 → 命令行和 AI 工具”中选择：
   - **只能查看**：节点、规则、日志、连接（包括正在访问的网站）、流量统计，也可以预览修改。
   - **可以查看和切换**：另外可以切换节点和模式、添加规则，以及提出成批的规则改动，由你在云帆里确认。

   “允许查看访问汇总”单独控制，默认关闭。它让 AI 工具读到最近 7 天哪些软件访问过哪些网站、各多少次，分析规则时有用。
2. 点“安装命令”，`yunfan` 会链接到 `~/.local/bin`。这个目录要在 `PATH` 中。
3. 给 Claude Code 使用时，在终端运行：

   ```bash
   claude mcp add --scope user yunfan -- ~/.local/bin/yunfan mcp
   ```

   其他工具把 `~/.local/bin/yunfan mcp` 设为 stdio 服务。

4. 让 Claude Code 和 Codex 知道怎样使用，可以再运行 `yunfan skill install`。它把说明写到 `~/.claude/skills/yunfan/` 和 `~/.codex/skills/yunfan/`（只写已有的那个工具），`yunfan skill` 只显示内容。

## 命令

输出都是 JSON，出错时返回码不为 0。`yunfan help` 列出全部命令。

| 命令 | 作用 | 需要的权限 |
| --- | --- | --- |
| `yunfan status` | 是否运行、模式、当前节点和延迟 | 查看 |
| `yunfan nodes` | 策略组、节点和延迟 | 查看 |
| `yunfan test-delays [group]` | 重新测速 | 查看 |
| `yunfan lookup <address>` | 一个地址命中哪条规则、走哪个节点 | 查看 |
| `yunfan rules [search]` | 规则、分组说明和命中次数 | 查看 |
| `yunfan rule-sets [address]` | 规则集；写了地址就只列出包含它的 | 查看 |
| `yunfan usage [days] [search] [limit]` | 软件访问过的网站、走的线路和次数 | 查看，并允许访问汇总 |
| `yunfan compare <address>` | 直连和走节点各要多少毫秒 | 查看 |
| `yunfan connections [search] [limit]` | 当前连接 | 查看 |
| `yunfan traffic [days]` | 流量统计 | 查看 |
| `yunfan problems [limit] [search]` | 最近的警告和错误；写了文字就只列出包含它的 | 查看 |
| `yunfan check-network` | 是本地网络还是节点的问题 | 查看 |
| `yunfan services`、`yunfan check-services` | 节点出口和可用的服务，后者重新检测 | 查看 |
| `yunfan select <group> <member> [--dry-run]` | 切换节点 | 切换 |
| `yunfan set-mode <mode> [--dry-run]` | 切换模式：`rule`、`global`、`direct` | 切换 |
| `yunfan add-rule <kind> <value> <target> [note] [minutes] [group] [--dry-run]` | 添加规则，添加前自动备份；写了分钟数（1 到 43200，即 30 天）就到期自动删除 | 切换 |
| `yunfan edit-rules <changes> <reason> [--dry-run]` | 提出成批的规则改动，见下 | 切换 |
| `yunfan proposal` | 上一批改动的结果 | 查看 |

加 `--dry-run`（MCP 中是参数 `dry_run`）只说明会改什么：从哪里改到哪里、之后走哪个节点、会断开几个连接、替换哪条规则，不做任何修改。预览和真正的修改是同一段代码，结果一致。`changed` 为 `false` 表示本来就是这样。预览只需要“只能查看”的权限。

## 整理规则

让 AI 工具“看看我的规则有什么可以优化的”，它会读取规则、命中次数和访问汇总，再用 `edit_rules` 提出改动：

1. 云帆弹出清单，逐条写明会改什么，以及是否会断开连接；规则集改了哪几行，也全部列出。窗口没有打开时会发通知。清单由云帆根据实际改动生成，只有理由是 AI 写的。
2. 点“应用”才会修改。整批一起生效，有一处不对就全部不改；应用前自动备份。关掉窗口等于不应用。
3. 应用后可以点“撤销”。之后又改过规则的，在“设置 → 数据和工具 → 备份”中恢复。

可以改备注、去向、条件、顺序和分组，添加和删除规则，添加、修改和删除规则集。一次最多 200 处。确认之前又改过规则的，这一批会失效，需要重新提出。

## HTTP

其他程序可以通过 HTTP 使用同样的操作：

```bash
yunfan http          # 默认端口 7899，可以在后面写别的端口
```

它显示一个随机 token，按 Control-C 就停止。要让 token 固定，设置环境变量 `YUNFAN_TOKEN`（至少 16 个字符）。

```bash
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:7899/v1            # 全部操作
curl -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:7899/v1/lookup?address=example.com"
curl -H "Authorization: Bearer $TOKEN" -d '{"mode":"rule","dry_run":true}' http://127.0.0.1:7899/v1/set_mode
```

查看可以用 GET，参数写在网址里；修改只能用 POST，参数是 JSON。出错时状态码是 4xx，内容是 `{"error": "…"}`。

## 边界

- 应用本身通过数据目录里的 `agent.sock` 通信，不监听网络端口。只有运行 `yunfan http` 时才有一个端口，它只接受本机连接，并且要求 token。文件只有当前用户能访问，但同一用户下的任何程序都能连接，所以默认关闭。
- 不提供订阅链接、密码，也不能停止内核或修改设置，包括这个权限本身。删除规则和规则集必须由你在云帆里确认。
- 规则集的下载地址会显示给 AI 工具，问号后面的参数，以及网址里的用户名和密码除外。路径里有密钥的，不要开启这项功能。
- “只能查看”不等于不联网：`lookup` 和 `compare` 会解析或连接 AI 工具给出的地址，测速和检查网络、服务也会访问外部网站。MCP 中这些操作带有 `openWorldHint`。读到不可信内容的 AI 工具，可能借此把信息带出去。
- 恢复备份不会改变这个权限。
- 打开云帆以来的最近 10 次修改列在设置里，更早的在“日志”页。
