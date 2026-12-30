# Installation

English · [简体中文](install.md)

You need a Mac with Apple silicon and macOS 14 or later.

## Installing with Homebrew

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

This puts `Yunfan.app` into Applications and links the `yunfan` command into Homebrew’s `bin` folder. Use the full name as above: Homebrew then trusts this cask, and no others.

If you installed Yunfan by hand before, add `--force` to change to Homebrew’s, and open Yunfan again. Subscriptions and settings stay.

### About the signature

Yunfan is only signed locally (ad hoc). It has no Apple developer certificate and is not notarized. Such apps carry a quarantine mark when they come from the internet, and macOS refuses to open them.

The commands above remove the mark from Yunfan, just like this one:

```bash
xattr -dr com.apple.quarantine /Applications/Yunfan.app
```

This affects Yunfan alone and changes none of the security settings of macOS. Homebrew first compares the SHA-256 of the download with the one in `Casks/yunfan.rb` in this repository, and stops if they differ. Without the mark, macOS no longer checks this app. If you do not want that, [build it yourself](../CONTRIBUTING.md#构建) (in Chinese).

## Installing by hand

1. Download `Yunfan-<version>-arm64.zip` and the `.sha256` file of the same name from [Releases](https://github.com/myxiaoao/yunfan/releases) into one folder.
2. Go to this folder in the terminal and check the file:

   ```bash
   shasum -a 256 -c Yunfan-*-arm64.zip.sha256
   ```

3. Unzip it and drag `Yunfan.app` into Applications.
4. Run the `xattr` command above. Or open the app once, and then allow it in “System Settings → Privacy & Security”.

## First use

Open Yunfan. Its window appears by itself as long as there is no kernel or subscription. The main button of the Overview is always the next step:

1. **Download and Install** the sing-box kernel, about 30 MB. Yunfan takes the latest stable version of the 1.14 series, which it was tested with, from sing-box’s releases on GitHub, and checks its SHA-256.
2. **Add Subscription…**: enter its link, or add nodes by hand. Only the nodes of a subscription are used. If it comes with rules and policy groups, “Has N rules…” on its card shows them first, and you can then import them.
3. **Start** the kernel. The default policy group `PROXY` uses the node with the lowest delay. To stay on one node, click it on the Nodes page. Sites in mainland China and the local network connect directly, ads are blocked, and services such as AI and YouTube can have a node of their own; everything else uses a node. See [the rules it comes with](guide.en.md#rules). The rule sets are downloaded within a minute or two of having a node; until then, those sites use a node too.
4. Choose which apps use the proxy. Both switches are always in the Overview as well:
   - **System proxy**: for apps that follow the system’s settings. It needs no administrator password.
   - **TUN mode**: takes all IPv4 traffic of this Mac. The first time, it needs an administrator password to let the kernel run as root. Read [what that means](../SECURITY.en.md#the-kernels-permission) and the [limits of TUN mode](guide.en.md#limits-of-tun-mode) first.
   - **Proxy port only**: with both switches off, only apps that you set to the proxy `127.0.0.1:7890` use it.

A green “Running” and the name of a node in the sidebar mean that it works. Gray means that no traffic is taken over, and orange that traffic does not go through a node.

From now on, Yunfan is only in the menu bar and has no Dock icon. The sailing boat is solid while the kernel runs, and hollow while it does not. To have the proxy after each start of your Mac, turn on “Open Yunfan at login” and “Start the kernel when Yunfan opens” in “Settings → General”.

### The kernel cannot be downloaded

Yunfan tries the system proxy, the running kernel and a direct connection in turn. If you cannot reach GitHub, turn on the system proxy of another proxy app and choose “Download and Install” again.

You can also provide the kernel yourself, for example from Homebrew:

```bash
brew install sing-box
mkdir -p ~/Library/Application\ Support/io.github.myxiaoao.yunfan
cp "$(brew --prefix)/bin/sing-box" ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
```

Then open Yunfan again. The file must be named `sing-box`. Yunfan is tested with sing-box 1.14; earlier versions may not accept its configs.

## Updating

Yunfan looks for new versions of itself and of the kernel once a day, and notifies you once about each. To look right away, click “Check for Updates” in either of the two places below.

- **Yunfan**: when there is a new version, choose “Update and Restart” in “Settings → General → About”. It downloads the new version from GitHub, verifies it, replaces itself and opens again. A kernel that was running goes on, and connections break for a few seconds. If the update fails, everything stays as it was. When the new version does not open within 90 seconds, the one before comes back by itself and tells you.

  You can also use Homebrew: `brew upgrade --cask yunfan`. It quits Yunfan and opens it again afterwards, which stops the proxy for some ten seconds. Older versions of Homebrew leave it closed, so open it yourself then. `2026.12.27` has no “Update and Restart” yet: update it once with Homebrew, or replace it by hand.
- **The kernel** is updated in “Settings → Kernel & Nodes”. Connections break for a few seconds, and an authorized kernel needs the password again. If the new kernel does not start, the old one comes back by itself.

## Uninstalling

1. Turn off “Open Yunfan at login” in “Settings → General”.
2. If this Mac is a gateway for other devices, set “Settings → Ports & Sharing → LAN devices” back to “Off”, which restores the forwarding setting of the system.
3. If you used Tailscale, choose “Log Out…” in “Settings → Tailscale”. Otherwise this Mac stays in the list of your devices.
4. If you used TUN mode, choose “Revoke…” in “Settings → Kernel & Nodes”. Otherwise a kernel that can run as root stays in the data folder.
5. Quit Yunfan. This turns off the system proxy.
6. Delete the app:

   ```bash
   brew uninstall --cask yunfan          # keeps subscriptions, rules and settings
   brew uninstall --zap --cask yunfan    # deletes all data too
   ```

   If you installed it by hand, move `Yunfan.app` to the Trash. All data is in `~/Library/Application Support/io.github.myxiaoao.yunfan`; delete it too when you no longer need it.
