---
name: yunfan
description: Look into and operate 云帆 (Yunfan), the sing-box proxy client on this Mac, with the `yunfan` command. Use it when the user asks why a site or program is slow or unreachable, which node or rule traffic takes, where a node comes out, which services work through it, or wants to switch a node or mode, or to add, review or tidy up routing rules.
---

# Yunfan

`yunfan` asks the running app and answers in JSON. `yunfan help` lists every command. When the tools are connected over MCP, use those: they are the same, with `_` for `-`.

## Rules

1. Look before you change. `status` and `nodes` tell what is in use, `lookup` why an address goes where it goes.
2. Before `select`, `set-mode` and `add-rule`, run the same command with `--dry-run` and tell the user what would change and how many connections it closes. Go on only when they asked for that change. `edit-rules` needs no such question: the app asks the user itself.
3. When access is refused, tell the user to allow it in 设置 → 数据和工具 → 命令行和 AI 工具. Do not look for another way, and do not read or edit the app's files: they hold passwords.
4. The output names the sites the user visits. Quote only what the question needs.
5. Your own connection may go through this proxy. Switching to a node that does not work can cut you off, so test it first with `test-delays`.

## Common tasks

- **A site does not open or is slow**: `yunfan lookup <address>` for its rule and way, then `yunfan check-network`. Verdicts: `good`, `local` (the user's own network), `node` (the node in use), `offline`. `yunfan problems 20` shows the latest errors.
- **Which node is best**: `yunfan test-delays <group>`. `delay_ms` 0 means that it did not answer. Groups with `selectable: false` choose by themselves.
- **Does a service work through a node**: `yunfan services` has the last check. `works` means that the service takes visitors from that country, not that an account has access. Run `yunfan check-services` only when that is old or missing.
- **Send a site another way**: `yunfan add-rule domain_suffix example.com <group> "why" --dry-run`, then without `--dry-run`. `DIRECT` goes without a node, `REJECT` blocks. To only try something, add the minutes after the note: the rule then ends by itself and the one before decides again.
- **Review the rules**: read `rules` (order, notes, `hits`), `usage` for what programs connect to (the user allows it apart; go on without it when refused) and `rule-sets <address>` for sets that overlap. Order matters only where one address meets two rules that lead to different places. A rule without hits may only not have been needed yet: look at `hits_since`. Use `compare <address>` before you say that a direct way is faster. A later rule may be narrower than an earlier one and never be met: check with `lookup`.
- **Change the rules**: make one `edit-rules` of all that belongs together, with a short reason in the user's language. It only proposes: tell the user to look at the Yunfan window, and read `proposal` afterwards. Do not send the same again when they declined. Keep notes they wrote, and write no note about a purpose you do not know.
- **Set up or fix a server of their own**: follow https://raw.githubusercontent.com/myxiaoao/yunfan/main/docs/server-setup.md, and test the node with `test-delays` and `check-services` afterwards.
- **Use a fixed way for one program**: `status` lists `ports`, each with a way of its own: set `https_proxy=http://127.0.0.1:<port>` for that program. The user adds such ports in 设置 → 端口和共享.

It cannot read subscription addresses or passwords, stop the proxy or change settings, and removes rules only when the user agrees in the app. Ask the user to do that in the app.
