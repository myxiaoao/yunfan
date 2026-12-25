# 命令行和 AI 工具

云帆可以由终端命令 `yunfan` 和支持 MCP 的 AI 工具（例如 Claude Code）查看和操作。默认关闭。

## 开启

1. 在“设置 → 通用 → 命令行和 AI 工具”中选择：
   - **只能查看**：节点、规则、日志、连接（包括正在访问的网站）、流量统计。
   - **可以查看和切换**：另外可以切换节点和模式、添加规则。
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
| `yunfan rules [search]` | 规则 | 查看 |
| `yunfan connections [search] [limit]` | 当前连接 | 查看 |
| `yunfan traffic [days]` | 流量统计 | 查看 |
| `yunfan problems [limit]` | 最近的警告和错误 | 查看 |
| `yunfan check-network` | 是本地网络还是节点的问题 | 查看 |
| `yunfan services`、`yunfan check-services` | 节点出口和可用的服务，后者重新检测 | 查看 |
| `yunfan select <group> <member> [--dry-run]` | 切换节点 | 切换 |
| `yunfan set-mode <mode> [--dry-run]` | 切换模式：`rule`、`global`、`direct` | 切换 |
| `yunfan add-rule <kind> <value> <target> [note] [minutes] [--dry-run]` | 添加规则，添加前自动备份；写了分钟数就到期自动删除 | 切换 |

加 `--dry-run`（MCP 中是参数 `dry_run`）只说明会改什么：从哪里改到哪里、之后走哪个节点、会断开几个连接、替换哪条规则，不做任何修改。预览和真正的修改是同一段代码，结果一致。`changed` 为 `false` 表示本来就是这样。预览同样需要“可以查看和切换”的权限。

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
- 不提供订阅链接、密码，也不能停止内核、删除内容或修改设置，包括这个权限本身。
- 恢复备份不会改变这个权限。
- 每次修改都会显示在设置里的“最近一次”。
