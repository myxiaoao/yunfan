# Command line and AI tools

English · [简体中文](agent.md)

The `yunfan` command, and AI tools that support MCP such as Claude Code, can look at Yunfan and control it. This is off by default.

To have an AI tool help you install Yunfan or move from another app, give it the address of [agent-setup.md](agent-setup.md); see the [README](../README.md#let-claude-code-or-another-agent-help).

## Turning it on

1. In “Settings → Data & Tools → Command line and AI tools”, choose one:
   - **View only**: nodes, rules, logs, connections (including the sites being visited) and traffic. Changes can be previewed.
   - **View and switch**: also switch nodes and modes, add rules, and propose changes to many rules at once, which you confirm in Yunfan.

   “Allow the visit summary” is separate and off by default. It lets AI tools read which apps visited which sites in the last 7 days, and how often, which helps them to look over your rules.
2. Choose “Install Command”. This links `yunfan` into `~/.local/bin`, which has to be in your `PATH`.
3. For Claude Code, run this in the terminal:

   ```bash
   claude mcp add --scope user yunfan -- ~/.local/bin/yunfan mcp
   ```

   In other tools, add `~/.local/bin/yunfan mcp` as a stdio server.

4. To tell Claude Code and Codex how to use it, you can also run `yunfan skill install`. It writes the instructions to `~/.claude/skills/yunfan/` and `~/.codex/skills/yunfan/`, for the tools you have. `yunfan skill` only shows them.

## Commands

All output is JSON, and the exit code is not 0 after an error. `yunfan help` lists all commands.

| Command | What it does | Needs |
| --- | --- | --- |
| `yunfan status` | Whether it runs, the mode, the current node and its delay | View |
| `yunfan nodes` | Policy groups, nodes and delays | View |
| `yunfan test-delays [group]` | Tests the delays again | View |
| `yunfan lookup <address>` | Which rule an address matches, and which node it uses | View |
| `yunfan rules [search]` | Rules, the descriptions of their groups, and how often they matched | View |
| `yunfan rule-sets [address]` | Rule sets; with an address, only those that contain it | View |
| `yunfan usage [days] [search] [limit]` | The sites apps visited, their routes and how often | View, and the visit summary |
| `yunfan compare <address>` | How many milliseconds it takes directly and through the node | View |
| `yunfan connections [search] [limit]` | Current connections | View |
| `yunfan traffic [days]` | Traffic | View |
| `yunfan problems [limit] [search]` | Recent warnings and errors; with a text, only those that contain it | View |
| `yunfan check-network` | Whether the local network or the node is to blame | View |
| `yunfan services`, `yunfan check-services` | The exits of nodes and the services that work there; the second checks again | View |
| `yunfan select <group> <member> [--dry-run]` | Switches nodes | Switch |
| `yunfan set-mode <mode> [--dry-run]` | Switches the mode: `rule`, `global` or `direct` | Switch |
| `yunfan add-rule <kind> <value> <target> [note] [minutes] [group] [--dry-run]` | Adds a rule after making a backup; with minutes (1 to 43200, which is 30 days), it deletes itself after that time | Switch |
| `yunfan edit-rules <changes> <reason> [--dry-run]` | Proposes changes to many rules, see below | Switch |
| `yunfan proposal` | What became of the last proposal | View |

With `--dry-run` (`dry_run` in MCP), a command changes nothing and only says what it would change: from what to what, which node is used then, how many connections close, and which rule is replaced. The preview comes from the same code as the change itself. When `changed` is `false`, everything is that way already. Previews only need “View only”.

## Tidying up rules

Ask an AI tool what could be better about your rules. It reads the rules, how often they matched and the visit summary, and proposes changes with `edit_rules`:

1. Yunfan shows a list that says for each change what it does, and whether it closes connections. When lines of a rule set change, all of them are listed. If the window is closed, you get a notification. Yunfan writes the list from the actual changes; only the reason comes from the AI.
2. Nothing changes until you choose “Apply”. The changes are made together, or not at all if one of them is wrong, and after a backup. Closing the window means no.
3. You can choose “Undo” afterwards. If you changed rules since, restore the backup in “Settings → Data & Tools → Backups” instead.

It can change notes, routes, conditions, the order and groups, add and delete rules, and add, change and delete rule sets, up to 200 changes at a time. If rules change before you confirm, the proposal no longer holds and has to be made again.

## HTTP

Other programs can do the same through HTTP:

```bash
yunfan http          # port 7899 by default; add another one if you like
```

It shows a random token, and stops when you press Control-C. For a token that stays the same, set the environment variable `YUNFAN_TOKEN` to at least 16 characters.

```bash
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:7899/v1            # everything it can do
curl -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:7899/v1/lookup?address=example.com"
curl -H "Authorization: Bearer $TOKEN" -d '{"mode":"rule","dry_run":true}' http://127.0.0.1:7899/v1/set_mode
```

Use GET to look at something, with the arguments in the URL. Changes only work with POST, with the arguments as JSON. Errors have a 4xx status and the body `{"error": "…"}`.

## Limits

- The app itself uses `agent.sock` in the data folder and listens on no port. Only `yunfan http` opens one, which only accepts connections from this Mac and asks for the token. Only your user can open the socket, but so can every program that runs as your user, which is why this is off by default.
- Subscription links and passwords are not given out. The kernel cannot be stopped and settings cannot be changed, including this permission. Rules and rule sets are only deleted after you confirm it in Yunfan.
- AI tools see the addresses of rule sets, but not what follows a question mark, nor a user name and password in them. If a path contains a key, do not turn this on.
- “View only” does not mean offline. `lookup` and `compare` look up or connect to an address the AI tool gives, and testing delays and checking the network or services reach out as well. In MCP, these have `openWorldHint`. An AI tool that reads content you cannot trust might be led to carry information out this way.
- Restoring a backup does not change this permission.
- The last 10 changes since Yunfan was opened are listed in the settings, and earlier ones on the Logs page.
