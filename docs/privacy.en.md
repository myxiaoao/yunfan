# Privacy

English · [简体中文](privacy.md)

Yunfan has no servers of its own. It collects no usage data, and sends no statistics or crash reports.

## Services Yunfan connects to

Besides your own nodes and subscription links, Yunfan only connects to other services in these cases.

| Service | When | What for |
| --- | --- | --- |
| `api.github.com`, `github.com`, `release-assets.githubusercontent.com` | When installing the kernel; after Yunfan opens, and once a day from then on | To look for new versions of Yunfan and sing-box, and to download them when you update |
| The addresses of rule sets, often `raw.githubusercontent.com` | For the rule sets it comes with, once there is a first node; when you add a rule set or a rule for a common service; then once a day, which you can change | To update rule sets |
| `www.gstatic.com` | When testing delays, also after the kernel starts and for automatic policy groups; while the kernel runs, once a minute for the nodes in use. While the window is closed or out of sight, nodes that just received data or that nothing uses are skipped | To test delays. You can change the address |
| `connect.rom.miui.com` | When you check the network, and when a node does not respond | To see whether the local network is to blame |
| The websites of Baidu, Tencent, Bilibili, Google, YouTube, Wikipedia, ChatGPT, Claude, Gemini, GitHub, npm and Docker, and those you add | When you choose “Check Common Sites” | To see whether they open by the rules in use, without signing in |
| `speed.cloudflare.com`, `cachefly.cachefly.net` | When a “Fastest download” policy group is used, or when you test the download speed | To test the download speed of nodes |
| `ipinfo.io`, `www.cloudflare.com` | When you choose “Check Exits and Services” | To find the exit IP, country and city of nodes |
| `api.openai.com`, `claude.ai`, `www.netflix.com`, `www.tiktok.com`, `www.youtube.com` | When you choose “Check Exits and Services” | To see whether these services are available where a node is, without signing in |
| `223.5.5.5` (Alibaba’s DNS) | While the kernel runs | To look up domains that connect directly. You can change it. With “Use public DNS”, it is the DNS server of the system too |
| The servers of Tailscale, or the control server you entered, and the relays it names | While the kernel runs with “Join Tailscale” on | To log in and to find your devices. Encrypted traffic goes through the relays when there is no direct way. The kernel turns off the log uploads of Tailscale |
| The WebDAV server you entered | Once “Back Up over WebDAV” is set up: when you back up, by hand, daily or weekly, and when you restore | Keeps backups, encrypted on this Mac before they are uploaded |

When a subscription cannot be downloaded directly, Yunfan tries again through a node or the system proxy, and the provider sees their IP.

All these services see the IP a request comes from: that of the node if it goes through one, and your own if it is direct.

The browser extension opens `www.cloudflare.com/cdn-cgi/trace` to find the exit of web pages; see [its page](../extension/README.en.md#what-it-does).

## What is stored on your Mac

All of it is in `~/Library/Application Support/io.github.myxiaoao.yunfan`:

- Subscription links, nodes, rules and settings, and automatic backups of them: the last 10, and one a day for the last 7 days
- The address, the user name and the passwords for backups over WebDAV; these are not part of a backup
- Traffic of the last 90 days by date, node and app, without the addresses visited
- LAN sharing: the IP address, the traffic of each day and the last use of devices that used the proxy, for 90 days; and the names you give devices, with their MAC or IP address
- Switching by network: the names of the networks you set up, and the MAC addresses of their routers
- Tailscale: the IP addresses of devices that connected to this Mac or went online through it, their traffic of each day and when they were there last, for 90 days
- The Tailscale login, which is not part of a backup; only root can read it while the kernel runs as root. The list of its devices is only kept in memory. For ports that are open to chosen devices, the settings keep the names and IP addresses of these. To tell you of new devices, they also keep the IP addresses of those seen before. The names of networks you were logged in to before are kept too, with what was open in each, for when you are back. None of this is part of a backup. A route you choose for a device is in the template with its IP address, which is part of a backup
- The exits found for nodes: IP address, region and which services work
- The cache of the kernel, which has domains, the fake IP addresses given to them, and the IP addresses found for them in the last day
- How often each rule matched
- Logs, which contain the domains that were visited, the devices that Tailscale ports were opened to, and the networks that were shared. They are kept for 7 days and take up to about 40 MB in all; older ones are deleted automatically

A diagnosis is only made when you open it. It is neither stored nor sent.

The lists of open and closed connections, and the traffic by site under Traffic, are only in memory and are gone after you quit. The traffic by site is also cleared when the day is over.

## Command line and AI tools

This is off by default. When it is on, AI tools can read nodes, rules, logs and the sites being visited, and may send them to their provider. The summary of visits of the last 7 days needs another permission, which is off by default. They cannot read subscription links or passwords. See [Command line and AI tools](agent.en.md#limits).
