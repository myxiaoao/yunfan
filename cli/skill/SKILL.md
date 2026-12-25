---
name: yunfan
description: Look into and operate 云帆 (Yunfan), the sing-box proxy client on this Mac, with the `yunfan` command. Use it when the user asks why a site or program is slow or unreachable, which node or rule traffic takes, where a node comes out, which services work through it, or wants to switch a node or mode or add a routing rule.
---

# Yunfan

`yunfan` asks the running app and answers in JSON. `yunfan help` lists every command. When the tools are connected over MCP, use those: they are the same, with `_` for `-`.

## Rules

1. Look before you change. `status` and `nodes` tell what is in use, `lookup` why an address goes where it goes.
2. Before `select`, `set-mode` and `add-rule`, run the same command with `--dry-run` and tell the user what would change and how many connections it closes. Go on only when they asked for that change.
3. When access is refused, tell the user to allow it in 设置 → 通用 → 命令行和 AI 工具. Do not look for another way, and do not read or edit the app's files: they hold passwords.
4. The output names the sites the user visits. Quote only what the question needs.
5. Your own connection may go through this proxy. Switching to a node that does not work can cut you off, so test it first with `test-delays`.

## Common tasks

- **A site does not open or is slow**: `yunfan lookup <address>` for its rule and way, then `yunfan check-network`. Verdicts: `good`, `local` (the user's own network), `node` (the node in use), `offline`. `yunfan problems 20` shows the latest errors.
- **Which node is best**: `yunfan test-delays <group>`. `delay_ms` 0 means that it did not answer. Groups with `selectable: false` choose by themselves.
- **Does a service work through a node**: `yunfan services` has the last check. `works` means that the service takes visitors from that country, not that an account has access. Run `yunfan check-services` only when that is old or missing.
- **Send a site another way**: `yunfan add-rule domain_suffix example.com <group> "why" --dry-run`, then without `--dry-run`. `DIRECT` goes without a node, `REJECT` blocks. To only try something, add the minutes after the note: the rule then ends by itself and the one before decides again.
- **Use a fixed way for one program**: `status` lists `ports`, each with a way of its own: set `https_proxy=http://127.0.0.1:<port>` for that program. The user adds such ports in 设置 → 端口和共享.

It cannot read subscription addresses or passwords, stop the proxy, remove anything or change settings. Ask the user to do that in the app.
