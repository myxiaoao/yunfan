# Security

English · [简体中文](SECURITY.md)

## Reporting a vulnerability

Please do not describe security problems in a public issue. Report them in private with **Security → Report a vulnerability** in the GitHub repository, with the version, the effect and the steps to reproduce it. Logs and configs contain subscription links, passwords and visited sites; remove them first.

Only the latest version gets security fixes.

## The kernel’s permission

TUN mode and rules by app need a kernel that runs as root. Once authorized, the kernel’s file belongs to `root:admin` and has the mode `4750` (setuid).

This means that **every program that runs under an administrator account of this Mac can run this kernel as root, with any config**. A sing-box config can read and write files, so in effect these programs can become root without a password. Yunfan only asks for the password when you choose “Authorize…”, turn on TUN mode, update or revoke an authorized kernel, or turn the gateway on or off. The permission stays, also after you turn off TUN mode. Only administrators can run the kernel with it, so a standard account cannot authorize it. If you do not accept this risk, only use the system proxy and do not authorize the kernel.

When you no longer need it, choose “Revoke…” in “Settings → Kernel & Nodes”. This turns off TUN mode, and rules by app no longer work. Do this before you uninstall Yunfan too, or this kernel stays in the data folder. If the app is gone already, run this in the terminal:

```bash
sudo chown "$USER":staff ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
chmod 755 ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
```

If you used Tailscale, its login belongs to root too. Run this as well:

```bash
sudo chown -R "$USER":staff ~/Library/Application\ Support/io.github.myxiaoao.yunfan/tailscale
```

## When the kernel stops

Apps connect directly. Yunfan has no kill switch; see the [user guide](docs/guide.en.md#where-traffic-goes-when-the-kernel-stops).

## Where the kernel comes from

Yunfan only downloads the kernel from the releases of `github.com/SagerNet/sing-box`, and checks it against the SHA-256 that GitHub provides. Without one, or if it differs, nothing is installed.

It is not checked again when you authorize it: a program that can replace this file could also use the kernel after that, so a check would not stop it. If you suspect that the kernel was replaced, do not authorize it. Delete `sing-box` in the data folder and download it again.

Nodes in a subscription cannot name files on this Mac, for example a certificate. Such nodes are marked as unusable.

## What accepts connections

All of these are off by default, or only accept connections from this Mac:

| What | By default | Who can connect |
| --- | --- | --- |
| The proxy port `127.0.0.1:7890` | Open while the kernel runs | Programs on this Mac |
| Ports with a fixed route | None | Programs on this Mac; you can set a password |
| The control interface of the kernel | Open while the kernel runs | Programs on this Mac with the secret, which is random at each start |
| Command line and AI tools | Off | Programs of the current user, see [its limits](docs/agent.en.md#limits) |
| Tailscale | Off | The kernel opens Tailscale’s own port and only answers devices in your network; they can only connect to the ports you allow, none by default. The exception is Taildrop: when file sharing is on in the network, your own devices can send files to this Mac. The kernel puts them in `tailscale/files` in the data folder, and Yunfan cannot turn that off. Sharing networks and the exit node are off by default too; they let your devices reach the networks you enter, or go online through this Mac, see [the guide](docs/guide.en.md#tailscale) |
| LAN sharing and the gateway | Off | Devices in the same network; you can set a password for the proxy, see [LAN devices](docs/lan.en.md) |

## Passwords and subscription links

They are in `~/Library/Application Support/io.github.myxiaoao.yunfan`, unencrypted, and only the current user can read them. Exported backups contain them too: with a password they are encrypted with Argon2id and XChaCha20-Poly1305, and without one you should not share them. Those sent to a WebDAV server always are encrypted that way. The QR codes of nodes and subscriptions contain them as well.

Importing a backup replaces your rules and nodes, and so decides where your traffic goes. Only import files you exported yourself. Yunfan refuses a backup with something it never writes itself, such as a setting that starts another program or reads a file of this Mac.

## Updates and the signature of the app

“Update and Restart” only downloads from the latest release of this repository. Yunfan checks the size, the SHA-256 and that the signature is intact before it replaces itself, and never goes back to an older version. The checksum comes from GitHub like the file, so this trusts the repository, just as Homebrew does.

Releases are only signed locally and not notarized by Apple. See [Installation](docs/install.en.md#about-the-signature).
