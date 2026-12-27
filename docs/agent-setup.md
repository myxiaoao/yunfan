# Setting up Yunfan with an AI agent

This page is for AI agents such as Claude Code or Codex that help someone install Yunfan (云帆), set it up, or move to it from another proxy app. People can read [Installation](install.en.md) ([简体中文](install.md)) instead.

Talk to the user in their language. The labels below are given in English and Chinese; the app shows one of them.

## Rules

- **Passwords stay out of the chat.** Subscription links, node links, config files and backups contain them. Do not ask for them, print them or open those files. The user enters or chooses them in the app.
- **Some steps are the user's.** Yunfan has no command to add subscriptions, import, start or stop the kernel, or change settings. Name the exact button and wait until they say it is done. Do not click for them unless they ask, and do not edit files in `~/Library/Application Support/io.github.myxiaoao.yunfan`.
- **Ask before anything that breaks connections**: quitting the old proxy app, starting Yunfan, TUN mode.
- **You may go offline.** If you reach your provider through the old proxy app, the switch cuts you off for a moment. Before it, give the user all steps up to “Running” (运行中), and tell them to open the old app again if something fails.
- TUN mode asks for the administrator password and lets the kernel run as root. Show the user [what that means](../SECURITY.en.md#the-kernels-permission) before they decide. Never ask for the password yourself.

## 1. Install

Yunfan needs Apple silicon and macOS 14 or later. Check with `uname -m` (`arm64`) and `sw_vers -productVersion`. Then:

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
open -a Yunfan
```

- Use the full name of the cask: Homebrew then trusts this one.
- If it says that there is already an App, the user installed Yunfan by hand. With their agreement, add `--force`.
- Without Homebrew, follow [Installing by hand](install.en.md#installing-by-hand). Do not install Homebrew only for this without asking.

## 2. First steps in the app

The main button of the Nodes page (节点) is always the next step. The user:

1. chooses **Download and Install** (下载并安装) for the sing-box kernel. If GitHub cannot be reached, the old proxy app can stay on for this, with its system proxy;
2. chooses **Add Subscription…** (添加订阅…) and enters the link. When moving from another app, do step 4 first;
3. chooses **Start** (启动), after the old proxy app has quit;
4. turns on **System Proxy** (系统代理), or **TUN Mode** (TUN 模式) if apps that ignore the system proxy have to use it too.

## 3. Let the agent in

Access is off by default. If the user wants your help with rules and nodes, they set **Settings → Data & Tools → Command line and AI tools** (设置 → 数据和工具 → 命令行和 AI 工具) to **View and switch** (可以查看和切换). **View only** (只能查看) is enough to check things. Then:

```bash
yunfan status            # does it run, which node, which port
yunfan skill install     # tells Claude Code and Codex how to use it
claude mcp add --scope user yunfan -- "$(brew --prefix)/bin/yunfan" mcp    # Claude Code, optional
```

`yunfan help` lists all commands, and [Command line and AI tools](agent.en.md) explains them. The output names sites the user visits: quote only what is needed.

## 4. Move from another app

Yunfan imports Clash, mihomo and Surge configs, and the rules in Surge modules. Apps built on Clash or mihomo, such as Clash Verge Rev, have such a config. From a sing-box config it only takes the nodes: add its link as a subscription, or paste node links.

1. Find out which app is in use, and whether the config came from a link or is a file on this Mac. A link is better: the nodes then update by themselves.
2. For a file, find its path by name only, and do not read it. Common places are `~/.config/clash`, `~/.config/mihomo`, and the app's folder in `~/Library/Application Support`. The menu of the old app often has “Open Config Folder” or an export.
3. Leave the old app running. The user goes to **Settings → Data & Tools → Import from another app** (设置 → 数据和工具 → 从其他软件导入), chooses **Choose File…** (选择文件…) or **From URL…** (从网址…), and looks at the preview. It lists each rule and policy group, and what is left out with the reason. Nothing is added before they choose to import, and a backup is made first.
4. Scripts, rewrites, HTTPS decryption and override scripts are not taken over. Tell the user which of these they used.
5. Now switch over: in the old app, turn off its system proxy and TUN mode and its start at login, then quit it. Two apps cannot share port 7890, nor run TUN mode at once. Then the user chooses **Start** in Yunfan.
6. Keep the old app installed for a few days, as a way back.

## 5. Check

With access:

- `yunfan status` says `running: true` and names a node.
- `yunfan check-network` says `good`.
- `yunfan lookup <address>` for a few sites the user cares about: compare the route with what the old app did.
- `yunfan problems 20` has nothing new.

Without access, a green “Running” (运行中) in the sidebar and **Check Common Sites** (检查常用网站) show the same.

## 6. Adjust

- **One site or service**: `yunfan add-rule domain_suffix example.com <group> "why" --dry-run`. Say what it would change, and run it without `--dry-run` once the user agrees. `DIRECT` goes without a node, `REJECT` blocks.
- **Many rules**: propose them together with `yunfan edit-rules`. The user confirms the list in Yunfan and can undo it.
- **AI, streaming and other common services**: the user can add them under **Rules → Add Rule… → Common service** (规则 → 添加规则… → 常用服务), which also downloads the rule sets.
- **One browser profile or program in one region**: a port with a fixed route, under **Settings → Ports & Sharing** (设置 → 端口和共享).

When you are done, tell the user what was installed, what was changed, what was not taken over, and that they can set the access back to **Off** (关闭).
