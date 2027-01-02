# User guide

English · [简体中文](guide.md)

Not installed yet? See [Installation](install.en.md).

## Window and menu bar

Yunfan lives in the menu bar and has no Dock icon. Closing the window does not stop the proxy. To quit, choose “Quit Yunfan” from the menu of the menu bar icon, or press ⌘Q in the window, which asks first while the kernel runs. The icon is solid while the kernel runs, and hollow while it does not.

The window opens with the Overview: which node the traffic of this Mac goes through and where it comes out, the speed, how much of today’s traffic went through nodes, what is left of the subscription, the connections that moved the most, where each policy group leads, and the services that work from the node. The system proxy, TUN mode, the mode and “Check Network…” are here too. Click “Routing” or the node on the route to open the Rules or Nodes page. The exit and the services show once they were checked; until then, click “Check Exits”.

Blue stands for traffic through a node, teal for a direct connection, and red for what is blocked, on every page.

The lower part of the sidebar always shows whether the proxy runs, the node in use, its exit and the speed. The color of the status:

- **Green**: traffic goes the way you chose.
- **Gray**: not running, traffic not captured, or the mode is “All direct”.
- **Orange**: traffic does not go through a node, for example because `PROXY` is set to Direct.
- **Red**: the kernel has an error.

The end of the Overview shows the versions of the kernel and Yunfan, and the memory they use, updated every 3 seconds, as “Memory” in Activity Monitor. While the kernel runs as root, macOS only tells a number that includes shared memory, so it starts with “≤”; the kernel usually uses about half of that. The buttons beside them restart each one, and are also in the menu of the menu bar icon:

- **Restart Kernel**: existing connections close and are back after a few seconds.
- **Restart Yunfan**: restarts the kernel too, and starts it again if it was running.

A dot beside the name of a page means that something needs your attention. Rest the pointer on it to see what.

| Shortcut | What it does |
| --- | --- |
| ⌘1 to ⌘7 | Open Overview, Nodes, Subscriptions, Rules, Connections, Logs or Settings |
| ⌘, | Open Settings |
| ⌘F | Find |
| ⌃⌘S | Collapse or expand the sidebar, as the icon beside the window buttons does |
| ⌘W | Close the window |

“Settings → General → Global Shortcuts” has keys that work in every app: to open the window, start or stop, turn the system proxy and TUN mode on or off, and change the mode. None are set at first. When the window is not in front, a notification tells what came of it. A shortcut needs two modifier keys, or a function key alone, and is marked when another app has it.

Search fields take several words, separated by spaces. A minus sign leaves a word out, as in `chrome -helper`.

The language follows macOS: Chinese or English, whichever comes first in your preferred languages, and English when neither is among them. To use a fixed one, choose it in “Settings → General → Language”. The font, and the speed in the menu bar, are on the same page.

## Subscriptions

On the Subscriptions page, choose “Add Subscription…” and enter a link, or paste node links to add nodes by hand.

- Supported: Clash configs, sing-box configs, and `ss`, `vmess`, `vless`, `trojan`, `anytls`, `tuic`, `hysteria`, `hysteria2`, `snell`, `naive+https`, `socks5` and `http` links (also in Base64). Snell works from v4 to v6, and ShadowTLS together with Shadowsocks and Snell. Shadowsocks through ShadowTLS carries UDP only when the server supports UDP over TCP.
- **QR codes**: paste a screenshot of the code into a field, drop a picture on the form, or choose one under “QR code”. That only fills in the form; check it, then click “Add”. Codes of subscription links and node links work, and those that carry a subscription in a link such as `clash://` or `sing-box://`. The picture is read on this Mac and not uploaded.
- **Import from a page**: a `clash://` or `sing-box://` link on the page of your provider opens “Add Subscription” with the URL filled in; check it, then click “Add”. When other apps on the Mac open such links too, macOS decides which one gets it. If that is not Yunfan, copy the URL of the subscription and add it yourself.
- Chains that come with a subscription (`dialer-proxy` in Clash, `underlying-proxy` in Surge, `detour` in sing-box) work as they are. The entry has to be a plain node of the same subscription; when it is a policy group or a chain itself, the node says so.
- When the provider tells how much traffic was used, Yunfan estimates from the last 7 days when it runs out. The card shows the date, and you are reminded when it is less than 7 days away. It takes at least 2 days of records, and nothing is shown when the traffic lasts for a month or until the subscription ends. Providers do not tell when the traffic is reset, so the estimate does not count that in.
- You are also reminded when a subscription ends within 3 days, when 90% of its traffic is used, and when 3 updates in a row have failed. Each is told once.
- Nodes the kernel does not support show the reason, and do not affect the others.
- Updates are downloaded directly first. If that fails, links that start with `https` are tried through the system proxy, then through the running kernel. `http` links are not encrypted and never go through a node.
- Only the nodes of a subscription are used; Yunfan manages the rules. If a subscription comes with rules, its card has “Has N rules…”. It opens a preview first, with each rule and its route, the policy groups, the rule sets, and what is not carried over; you can search it. Nothing is added until you choose “Import”.
- Some providers write notices as nodes, such as the traffic that is left, the end of the plan or their website. Yunfan knows them by their names, shows them on the card, and keeps them out of policy groups. When the names of all nodes look like notices, they stay nodes. Nodes added by hand are not judged.
- Each subscription can be disabled, and has its own update interval under “…”. “Update All” updates all that are enabled.
- When an update adds, removes or renames nodes, the card names them for 7 days.
- **Chains**: choose “Chain” under “Add Subscription…”, and pick an entry node and an exit node. Traffic goes to the entry first and reaches websites from the exit, whose IP they see. A chain can be tested and chosen like any node, and follows both nodes when subscriptions update. When one of them is gone, it is not used and says why. Chains have two hops, whose ends cannot be policy groups or other chains. UDP needs an entry that supports it.
- Node names start with the name of the subscription, as in `Main / Tokyo 01`, so nodes of different subscriptions can have the same name.

## Nodes and policy groups

The Nodes page has the policy groups on the left, with the node each one uses now. Click a group to see its nodes on the right, and click a node to switch to it. Within a group, nodes are sorted by subscription, and then by delay or in their default order. `PROXY` is the default route: traffic that matches no rule goes there. A new installation uses the node with the lowest delay. Without any nodes, `PROXY` connects directly, so you stay online. “Other traffic” at the end of the Rules page can be sent elsewhere, and the sidebar then shows that node.

- **When a group only offers other policy groups**: if YouTube only has NODE, AUTO and Direct, for example, “Choose Specific Nodes” lists all nodes. Once you choose one, the group no longer follows NODE; choose NODE again to go back. When several policy groups are on the default route, “Add All Nodes…” does it for all of them. Neither changes the current choice, but existing connections close once.
- **When the chosen node is gone**: if the provider renames or removes it, the policy group uses its first member. Yunfan sends a notification and says at the top of the page what is used now. When a node of that name returns, it is used again.
- **When an automatic group changes nodes**: only new connections are affected. Existing ones stay on the old node and are closed only if it does not respond.
- **Never Go Direct** (when editing a policy group): traffic that rules send there only uses its nodes, in the Global and All direct modes too, and is refused when none works. The direct route, and groups that may lead to it, are left out of its members. The group that “Other traffic” uses cannot be locked. In the Global and All direct modes, what matches these rules still goes by the whole list, so rules above them count too. This does not hold while the kernel is stopped or after Yunfan quits.
- **Delay tests** go through the kernel and the node, just like real traffic. Right-click a node to test only that one. “What a delay counts”, in “Settings → Kernel & Nodes”, has two ways: the **round trip**, by default, is the time of one answer once the connection is there, which is closer to daily use. **With connecting** adds the time to connect and shake hands. The numbers are higher, as Clash shows them by default, and the colors for fast and slow follow. Changing it clears the earlier results and tests again. Automatic policy groups are compared by the kernel itself, which always counts connecting, whatever is chosen here. The small bars beside a delay are the last 12 tests since Yunfan was opened: taller is slower, and red is no answer. Windows narrower than 1240 pt leave them out.
- **Nodes that do not respond**: nodes that time out in a test are folded away, and left out of “Switch Node” in the menu bar. They come back once a test reaches them. Choose “Show N nodes without a response” under the policy group to see them, or search for them. The node in use always shows. When every node times out, it is most likely your own network, and none is folded. This only changes what is shown, not the members of the group. A node that says “Its server has no IPv4 address” or “The domain of its server does not exist” cannot be reached from another network either, as Yunfan connects to nodes over IPv4 only: tell the provider, or hide it.
- **Sharing a node**: right-click it, choose “QR Code…” and scan it with the proxy app on a phone. For a whole subscription, choose “QR Code…” under its “…”. The code contains the password, so anyone who has it can use it. A node with settings a link cannot hold, such as a chain, says that it cannot be shared. Hysteria 1, Snell and NaïveProxy nodes cannot be shared yet.
- **Hiding a node**: right-click it and choose “Hide This Node”, or hide it in the list of nodes of its subscription. You can search a long list there, for example for `V6`, and hide all it finds at once. It is in no policy group any more, also after updates, until you show it again there. A chain that uses a hidden node stops working too.
- **Delay test**: “Settings → Kernel & Nodes → Delay test” has the URL to test with, how often to test by itself (30 to 1800 seconds), and the tolerance: automatic groups only switch to a node that is at least this much faster.
- **Check Exits and Services** (in “…”) finds out where each node really comes out, and whether some common services work there. “Available in this region” does not mean that your account can use a service.
- **New Policy Group** (in “…”): choose manually, by lowest delay or by fastest download. Pick nodes by name, subscription, measured exit country or the services that work there, such as Claude; matching new nodes are added when subscriptions update.

There are three modes: **By rules**, **Global** and **All direct**. Normally, use “By rules”. Global uses the policy group named `GLOBAL`. Without one, it uses the route of “Other traffic”, or the first policy group if that route is direct.

“Switch automatically when a node fails”, in “Settings → Kernel & Nodes”, is off by default. It uses a “Lowest delay” group in the same policy group, and does nothing if there is none.

## Rules

Rules are matched from top to bottom, and the first match counts. What matches nothing is handled by “Other traffic” at the end. A new installation comes with the usual rules, so it works without any setup:

| Group | At first |
| --- | --- |
| Local network, China | Direct |
| WeChat and QQ | Direct; the kernel needs its permission to recognize apps |
| SSH, Apple services, Microsoft services in China | Direct |
| Ad blocking, Block PCDN | Blocked |
| Block QUIC to other countries | Blocks UDP 443; apps use TCP instead, which is more stable |
| By service | AI, GitHub, YouTube, Google, OneDrive, Microsoft, TikTok, Telegram, Netflix, PayPal and Crypto have a policy group each. They follow `PROXY` at first, and you can choose a node for each on the Nodes page |
| Keep the real IP private | **Disabled**. When enabled, calls and meetings in the browser may not work |

Disable or delete what you do not need. The rule sets are downloaded once there is a node, about 0.5 MB in all. If you never changed the rules of an earlier version, you get these with the update; otherwise yours stay as they are.

If you did change them and want these too, choose “Restore Built-in Rules…” in the “…” menu of the Rules page. It first lists the rules, policy groups and rule sets that will be added or changed. Nothing happens until you choose “Restore”, and a backup is made before. The rules you added stay and are matched first; built-in rules that you changed, disabled or deleted go back to their first route and state.

- **Adding rules**: by domain, part of a domain, app, IP, port or rule set. For a rule you only need for a while, choose how long it is valid; it then deletes itself. “Add Several” takes a list of domains, IPs or ports. With a rule set name, they become a rule set of your own that takes a single rule.
- **Common services**: choose “Common service” to give AI, YouTube, Netflix, Telegram and others their own route, or to connect directly to iCloud and to Apple’s and Microsoft’s services in China. The rule sets are downloaded automatically, which needs the kernel running and a usable node.
- **Groups**: rules can be grouped and annotated. Choose “New Group…” while you add a rule to make one. The Groups tab manages them: drag to reorder, edit the name and description, disable a group (its rules stay but have no effect), or delete it with its rules. Groups further up match first, so their order can change where traffic goes. A group without rules disappears. An imported module is a group too.
- **Order**: the “…” menu of a rule moves it up, down, or to the top or bottom of its group.
- **Turning a rule off**: choose “Disable” in its “…” menu. It stays in its place and does nothing until you choose “Enable”, also after you import the same config again.
- **Look Up**: enter a URL to see which rule it matches and which node it uses.
- **Match counts**: shown beside each rule. “Show Only Rules That Never Matched” helps you tidy up.
- **Blocked rules**: “Show Only Rules That Are Blocked” in the “…” menu lists the rules that can never match, and the rules that take their traffic first. The contents of rule sets count too. Only what is certain is listed: rules with several conditions, temporary rules and disabled rules are left out.
- **Apps**: give one app its own route. A name that ends in `.app`, such as `WeChat.app`, includes all helpers in the app; a process name only matches that process. Safari’s pages are loaded by the system’s `com.apple.WebKit.Networking`, so a rule for `Safari.app` does not affect them. Rules by app need an authorized kernel and have no effect without it; see [what this allows](../SECURITY.en.md#the-kernels-permission).
- **Rule sets**: a set of conditions that rules use by name. Sets added by URL are downloaded and updated regularly, and can also be Clash or Surge rule lists. “Change URL…” in the “…” menu keeps the rules as they are. Your own sets come first; “Edit…” changes their entries, one per line: `example.com` only matches that domain, `+.example.com` includes its subdomains, `10.0.0.0/8` matches IPs, and `DOMAIN-KEYWORD,ads`, `DST-PORT,443` and `PROCESS-NAME,curl` work too. Lines that start with `#` are comments. If a line is wrong, its number is shown and nothing is saved.

Changes to ordinary rules and to your own rule sets only affect new connections. They do not close existing ones.

## Connections and traffic

The Connections page shows the app, destination, rule, node and speed of each connection. Click one to see each step it takes: the app, the rule and policy group, the exit and the destination. One that failed says why, and you can go on to its rule or its log. Connections that a rule blocked are under “Closed” with that rule; an app that keeps trying the same site is listed once. While the pointer is over the list, the order stays as it is. Wider windows show more: the rule and a button to disconnect from 1000 pt, the policy group and the local port from 1200 pt, and the protocol and the total traffic from 1400 pt. The local port is the app’s end of the connection and can be compared with tools such as `lsof`; it is among the details too. Searching for the full port number finds it. You can also search one field, as in `app:Safari`, `node:"Tokyo 01"` or `-net:udp`; the fields are app, node, rule, host and net. “Show Only” in the right-click menu fills this in. Right-click a connection to add a rule for that site, its whole domain or the app. After a search, disconnecting from the “…” menu only affects the connections found. “Traffic” starts with the speeds of now, and counts by day, node and app and is kept for 90 days. The traffic of helpers counts for their app. With “Today” there is also “By site”, with one line for each domain; click one to choose its route. It only counts what moved today since Yunfan was opened, only in memory, and is cleared when you quit or the day is over.

## Ports with a fixed route

Add them in “Settings → Ports & Sharing”. Apps that connect to such a port take its route, whatever the Rules page and the mode say.

- **Its own rules** only affect this port.
- **Password**: without a user name no password is needed. The browser extension does not support ports with a password.
- **Speed limit** (experimental): shared by all connections to the port, TCP only. Yunfan relays the traffic to limit it, so the Connections page shows Yunfan as the app, and rules by app do not work for this port.
- **Forward to one address**: enter `host:port`, such as `db.example.com:5432`. Whoever connects to the port then reaches that address by the chosen route, over TCP and UDP. This is for databases, SSH, remote desktops and other programs that cannot use a proxy: have them connect to `127.0.0.1` and this port. The port is no proxy then, and has no rules or password of its own.
- **Browser extension**: keeps a browser profile on one port. See [its page](../extension/README.en.md).

If the chosen node or policy group no longer exists, connections are refused. They never take another route.

## Switching by network

In “Settings → Network → Switch by network”, set a mode and a route for the current network. Yunfan switches when you join it and switches back when you leave. What you change yourself in between is kept.

Yunfan recognizes a network by the MAC address of its router, as macOS only tells the name of a Wi-Fi network to apps with the location permission.

## Tailscale

> Experimental, and may still change.

Turn on “Join Tailscale” in “Settings → Tailscale”, choose “Log In…” and log in in your browser. You can then reach the devices in your Tailscale network. It is off by default. The Tailscale app is not needed: the kernel is a device of the network by itself. It stays connected as long as Yunfan runs, and after a restart you need not log in again.

- Reach devices by their IP address or full name, such as `nas.example.ts.net`. The short name `nas` works in apps that use the proxy. In TUN mode it is up to macOS whether it is found, so the full name is the safe choice.
- Rules and modes do not matter to it, and “Connections” shows it as Tailscale. Only apps that use the proxy can reach the network while TUN mode is off.
- **Devices and connections**: while it is on, “Connections” has a “Tailscale” view with all devices of the network: IP address, system, whether they are online or when they last were, and logins that end soon. Below each device are its connections, also those it makes to this Mac. Click a device for all there is to know: IPv4 and IPv6, domain, host name, account, route, traffic, what went through this Mac today and when its login ends, which you can copy at once. “Check Routes” shows whether a device is reached directly, and the delay. Without a direct way it goes through a relay, which is slower.
- **One way by default.** The other devices cannot reach this Mac through it. What was blocked is in “Connections → Closed”.
- **Open ports**: for remote control or screen sharing from your phone, open the ports of those services, such as 5900 for screen sharing (standard mode only, see below), or 21118 for direct connections of RustDesk. When a device wants to connect to a port that is not open, a notification names the device and the port: “Allow” opens it to this device over TCP and UDP, beside those that may already, and “Ignore” says nothing of that port again. Those you have not decided on are listed in “Settings → Tailscale”. You can also enter ports yourself, or choose from “Add a Service” by name, such as SSH, Paseo, Orca, T3 Code, OpenCode and Ollama. Those that run on this Mac come first, and nothing is open before you click “Save”. Herdr goes over SSH, so opening that is enough. That opens ignored ones too. A port you enter is open to every device; the menu of each port below lets you choose devices instead. Changing ports and devices closes no other connections, and at once those that are no longer allowed. Devices also reach services that only listen to this Mac, so these should ask for a password. The services see `127.0.0.1` as the source. Ports that are open though no app listens on them are pointed out, so you can remove them. The ports of Yunfan itself cannot be opened.
- **Use the standard mode for screen sharing**, for which 5900 is enough. The high-performance mode of macOS sends the picture to the IP address a connection comes from. For those by way of Tailscale that is `127.0.0.1`, so the picture never gets to the other side. Some apps try high performance first and fall back to the standard mode: turn it off there, and connecting is much faster. On the same local network, high performance works with the LAN IP of this Mac.
- **When it is slow, look at the route**: while a device is connected to this Mac, Yunfan checks the way to it. The details of the device say whether that was direct or through a relay, and the delay. A change of the route is in the log of Yunfan. If it is slow through a relay, try these:
  - Turn IPv6 on in your modem or router. A direct connection is more likely when both sides have a public IPv6 address.
  - Choose a policy group or a node in “Settings → Tailscale → Connect to relays through”, and this Mac connects to the relays by it. There is none of the official relays in mainland China, for example, and the direct way to one can be slow and lose packets. This only helps between this Mac and the relay, not between your phone and the relay. Logging in to Tailscale and connecting to its servers may go that way too; direct connections do not. When you choose one, the relays are tried through it first, which takes some seconds, and nothing is changed if none answers. Devices that need a relay cannot connect while this route fails later, so a policy group that chooses nodes by itself is best. When the chosen node is gone, the direct way is used again. Turning it on or off starts the kernel anew, which closes the connections. It does nothing without any node. Leave it direct if your own Headscale only uses relays of its own.
  - If your network has a public IPv4 address, enter a port such as 41641 in “Settings → Tailscale → Port for direct connections”, and have your router forward that UDP port to this Mac. The kernel takes another one when some other app has it.
- **Share networks**: lets your other devices reach the local network of this Mac from anywhere, such as a NAS and the router at home. Nothing is shared by default. “Edit…” starts with the network you are on, and nothing changes until you save. Only private networks can be entered. You also have to approve the network in the [Tailscale admin console](https://login.tailscale.com/admin/machines): open the menu of this Mac and choose “Edit route settings”. Linux devices only use it after `tailscale set --accept-routes`. This does not lead to this Mac itself: use its Tailscale IP and the open ports for that.
- **Use as an exit node**: when you are out, your phone and other devices go online through this Mac, by the rules, mode and nodes of Yunfan. Sites that only open at home work too. Off by default. After you turn it on, allow “Use as exit node” in “Edit route settings” in the admin console, and choose this Mac as the exit node in the Tailscale app of the phone.
  - The phone needs the Tailscale app. An iPhone can only use one VPN at a time, so no other proxy app can run beside it.
  - The speed depends on the upload of the network here, and on whether both reach each other directly. Traffic comes to this Mac first and leaves from here.
  - While it is on, “Connections → Tailscale” lets you choose a route for each device, such as one policy group for all of your phone, whatever the rules and the mode say. Rules that block and locked groups still count. The kernel loads its config again when you change it.
  - Rules by app do not apply to them. They cannot use the exit to reach private networks you do not share, ports of this Mac that are not open, or other Tailscale devices. IPv6 is an exception: another device of your home with a public IPv6 address can be reached by whoever knows that address.
  - The phone also asks this Mac for names, which the DNS settings of Yunfan answer.
- **Keep this Mac awake**: on by default while a port is open, a network is shared or this Mac is an exit node. It does not sleep by itself while plugged in, so devices can reach it any time. The display still turns off, and it sleeps as usual on battery or with the lid closed.
- **A notification tells you when a new device joins the network**, and what it can use. It can reach the ports that are open to all devices at once. If you do not know it, remove it in the admin console.
- While a device is connected to this Mac or goes online through it, subscriptions that are due wait until it is gone, for 6 hours at most: new nodes make the kernel load its config again, which would end your remote control. Updates you start yourself do not wait.
- LAN devices that use this Mac as proxy or gateway do not get into the Tailscale network either.
- **Subnet routes**: reach the networks your devices share, such as the one at home. Off by default. Turn it off when the network you are on has the same addresses.
- **Control server**: if you run Headscale yourself, enter its address. Another server needs a login of its own, and the one before is kept for when you go back.
- The switch only disconnects; you stay logged in. “Log Out…” takes this Mac out of the network and turns the switch off. Open ports, shared networks and the exit node are for one network: they close when you log out, or change the account or the control server, and are there again once you are back. Yunfan notifies you a week before the login ends, and when it has ended. Log out and in again to renew it, or choose “Disable key expiry” for this Mac in the admin console so that it never ends.
- Turning it on or off, or changing these settings other than the ports and who may connect to them, makes the kernel load its config again, which closes the connections. Each time that happens, these devices take about ten seconds to come back. Other sites do not.
- **Receive files**: your other devices can send files to this Mac with Taildrop. On a phone, for example, tap Share, choose Tailscale, and then this Mac. Files are saved to Downloads, with a number after the name when there already is one, and you are notified; click the notification to show them in the Finder. Nothing arrives while Yunfan is closed. If a file cannot be saved, you are told why and it is tried again after 10 minutes; the kernel keeps it meanwhile. If you want none, turn Taildrop off in the Tailscale admin console. With your own Headscale, turn it on in its config first.
- This Mac cannot send files with Taildrop or use the exit node of another device, and Tailscale SSH is not supported.
- If you have TUN mode leave `100.64.0.0/10` alone for the Tailscale app, there is nothing to change: Yunfan ignores that while its own Tailscale is on.
- Other apps with a Tailscale of their own (such as Rex), and the Tailscale app, need the real IP of `tailscale.com` in TUN mode, or they cannot log in. The default config has this. If you used Yunfan before and changed rules or settings, add the line `+.tailscale.com` to “Domains without a fake IP” in “Settings → Kernel & Nodes → DNS, sniffing and TUN”.
- Do not use it together with the Tailscale app: each would be a device of its own, and both want the same addresses.

## Import and backups

Both are in “Settings → Data & Tools”:

- **Import from another app**: reads Clash, mihomo and Surge configs, and the rules in Surge modules. You first see what will be added and what will be skipped. A policy group starts with the node it used by default. It only adds, and does not change your own rules and policy groups; you can choose whether “Other traffic” takes the route of the original config, as long as the default route that comes with Yunfan was not changed. Nodes imported from a URL become a subscription and update by themselves, those from a file do not. Rules and policy groups do not update by themselves: choose “Import Rules and Policy Groups Again…” in the “…” menu of the subscription, or import the same file again. This replaces the rules imported from there last time and no others, and keeps the nodes you added to those of the file. Rules you changed or moved to another group count as your own and stay.
- **Backups**: made automatically before each change to rules, subscriptions, policy groups, ports, DNS and similar settings. Restoring replaces rules, policy groups, ports, subscriptions and settings such as the appearance and automatic start, after backing up what is there now. The TUN, system proxy and sharing switches stay as they are. Backups contain subscription links and passwords. An exported one can have a password of its own: it is then encrypted, and restoring it asks for that. A forgotten password cannot be recovered. Do not share files without one, and only restore files you exported yourself. A file with settings that Yunfan never writes is refused.
- **Back Up over WebDAV**: keeps backups on your own server, or on a cloud drive with WebDAV. Choose “Set Up…”, enter the address of a folder, the user name and the password, and choose a backup password. Backups are encrypted on this Mac before they are uploaded, so the server cannot read them. Make them by hand, daily or weekly; when nothing changed no new one is made, and each Mac keeps its last 10. On another Mac, enter the same and choose “Restore from Server…”, which replaces the same things as above. The address has to begin with `https://`; a server in the local network can do with `http://`. The folder is created when it is not there, but the one above it has to exist. Cloud drives often want an app password rather than the one you sign in with. After you change the backup password, earlier backups still need the one from then: go back to it before you restore one.

## Common problems

### A config file is damaged

Restore an earlier backup in “Settings → Data & Tools → Backups”; “Open Backups” on the Nodes page takes you there. Damaged files are not deleted; they are renamed and stay in the data folder.

### A site does not open

1. Choose “Check Network…” in the Overview to see whether the local network or the node is to blame. Then choose “Check Common Sites” to open sites in China, elsewhere, for AI and for developers by the rules in use. It lists the delay, the rule and the route of each, and whether a site fails because no address was found, or with a timeout, a refusal or a certificate problem. You can add sites of your own.
2. Use “Look Up…” on the Rules page to check that the site matches the rule and uses the node you expect.
3. On the Connections page, open the connection and choose “View Log” to see where it fails. Connections that ended are under “Closed”. The Logs page also lists all problems.

Yunfan itself opens the sites, so rules by app do not apply. Sites with a certificate a company issued itself show a certificate problem, though they may open in a browser.

### Fixed IPs for domains, or the DNS server of a company

Open “Your own domains” under Settings → Kernel & Nodes → Advanced, and write one entry per line:

```text
nas.example 192.168.1.10
192.168.1.11 printer.example scanner.example
+.corp.example dns 10.0.0.53    # work
```

- The first two forms set an IP. The second is the format of a hosts file, so you can paste one. They only apply to the exact domains, without wildcards.
- `+.corp.example dns …` uses that DNS server for the domain and its subdomains. Addresses that start with `https://` work too. Yunfan connects to the server directly, not through a node.
- This only decides the IP of a domain. The rules still decide its route.
- Saving reloads the kernel and closes connections.

“DNS, sniffing and TUN” beside it has the MTU, domains without a fake IP, and address ranges that stay out of the TUN. There is usually no need to change them, unless an app or an internal network does not work.

### Commands in the terminal do not use the proxy

They ignore the system proxy. With TUN mode there is nothing to set up. With only the system proxy, choose “Copy Proxy Command” under “Settings → Network → Terminal”, paste it into the terminal and run it; it only affects that window. The menu of the menu bar icon has “Copy Terminal Proxy Command” too.

### Keeping addresses out of the system proxy

Add them under “Settings → Network → Exceptions”, one per line, such as `*.local` or `10.0.0.0/8`. This only affects the system proxy. With TUN mode, use a rule that sends them directly.

### Reporting a problem

Choose “Diagnosis…” in the Help menu or under Settings → General → About to copy the versions, the state and recent errors. Subscriptions, nodes, domains and IP addresses are left out. Yunfan never sends it by itself.

### Finding something in the logs

The search field of the Logs page searches the logs of the last 7 days and shows up to 1000 lines, the latest ones. The logs of the kernel take up to 25 MB, and older ones are deleted earlier, so with many connections they may cover less than 7 days. Enter domains, apps, levels, dates and times. Words separated by spaces must all match, and a minus sign leaves a word out, as in `error 12-26 -apple`.

- The icon at the end of a line shows only the lines of that connection, with the time since it started.
- Right-click the time or level of a line to see the kernel log of the same minute. Right-clicking the text copies what is selected.
- “Problems” leaves out connections that Yunfan closed itself, for example after the Mac slept. They are still under “Kernel”.
- “Yunfan” notes when a node stops responding and when it responds again. Once you switch away, the old node is no longer tested, so its recovery is noted the next time it is.
- Resets after sleep that follow each other are shown as one line under “Yunfan”. Search for “slept” to see each of them.

### Where traffic goes when the kernel stops

It goes out directly, without a node. Yunfan has no kill switch: while the kernel is stopped, after it quits unexpectedly and for the few seconds of an update, apps connect with your real IP. You get a notification when it does not start or keeps quitting, and the menu bar icon turns hollow.

For a browser where that is not acceptable, use a [port with a fixed route](#ports-with-a-fixed-route) and the browser extension. When the port is not open, pages fail to load and never take another route.

### Limits of TUN mode

- **IPv6 is blocked by default.** Yunfan only proxies IPv4. Apps that connect to a public IPv6 address are refused and then use IPv4. To reach IPv6 sites directly, turn off “Block IPv6” in “Settings → Network”; IPv6 traffic then does not go through Yunfan.
- **The system’s DNS server should have a public address.** Queries that macOS sends to an address in the local network do not enter the TUN. If your DNS server is the router, it may still answer them, and Yunfan tells you. “Use Public DNS” sets the system’s DNS server to `223.5.5.5` while TUN is running and restores the old one when it stops or Yunfan quits. The DNS of a VPN is not changed. `.lan` domains are still resolved by the router; other company-internal domains may not open.

### Sites do not open right after turning TUN on or off

macOS caches earlier DNS results. After TUN starts, Yunfan has the system look them up again, by changing the DNS servers of the network in use for about half a second. After TUN is turned off, sites you just visited may not open for a few seconds. Apps keep results of their own, so reopen an app where a site still does not open.

### “Another app or System Settings changed the system proxy”

Another proxy or VPN app, or System Settings, changed the system proxy, so traffic no longer goes through Yunfan. Yunfan does not take it back by itself; choose “Set Again”.

A proxy you had set before is restored when you turn off the system proxy or quit Yunfan, including its exceptions. If it needs a password, enter that again yourself: macOS does not let other apps read it.

### A port is in use

Another proxy app may be using port 7890. The message names it; if it cannot, the program usually runs as another user. Quit it, or choose another port in “Settings → Network → Proxy port”. Do not turn on the TUN mode of two apps at the same time.

### The log says “process not found”, and rules by app have no effect

The kernel can only see which app a connection belongs to while it runs as root. Authorize it in “Settings → Kernel & Nodes”, where you can also revoke this.

### No network after quitting

Look in “System Settings → Network → Details → Proxies” for a proxy at `127.0.0.1`, and turn it off. If you used “Use public DNS”, also check whether the DNS server is still `223.5.5.5`. Yunfan restores both when it quits normally. If that failed or it was forced to quit, it does so the next time it opens.

### Other devices have no network

See [LAN devices](lan.en.md).
