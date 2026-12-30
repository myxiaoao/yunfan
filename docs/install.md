# 安装

[English](install.en.md) · 简体中文

需要 Apple 芯片的 Mac 和 macOS 14 或更高版本。

## 用 Homebrew 安装

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

它会把 `Yunfan.app` 放进“应用程序”，并把 `yunfan` 命令链接到 Homebrew 的 `bin` 目录。要写完整的名称，Homebrew 才会信任这个 cask，不影响其他第三方的 cask。

已经手动安装过的，加上 `--force` 换成 Homebrew 的版本，再重新打开云帆。订阅和设置不变。

### 关于签名

云帆只有本地签名（ad hoc），没有 Apple 开发者证书，也没有经过公证。从网上下载的这类应用带有隔离标记，macOS 会拒绝打开。

上面的安装方式会自动去掉云帆的隔离标记，等同于执行：

```bash
xattr -dr com.apple.quarantine /Applications/Yunfan.app
```

它只处理云帆这一个应用，不改动系统的安全设置。Homebrew 会先核对安装包的 SHA-256，和仓库里 `Casks/yunfan.rb` 记录的不同就停止安装。去掉标记后，macOS 不会再检查这个应用；不接受这一点的话，可以[自己构建](../CONTRIBUTING.md#构建)。

## 手动安装

1. 从 [Releases](https://github.com/myxiaoao/yunfan/releases) 下载 `Yunfan-<版本>-arm64.zip` 和同名的 `.sha256` 文件，放在同一个文件夹。
2. 在终端进入这个文件夹，核对文件：

   ```bash
   shasum -a 256 -c Yunfan-*-arm64.zip.sha256
   ```

3. 解压，把 `Yunfan.app` 拖进“应用程序”。
4. 执行上一节的 `xattr` 命令，或者先打开一次，再到“系统设置 → 隐私与安全性”中选择仍要打开。

## 第一次使用

打开云帆，窗口会自动出现（还没有内核或订阅时才会）。“总览”的主按钮总是下一步要做的事：

1. **下载并安装** sing-box 内核，约 30 MB。云帆从 sing-box 的 GitHub 发布页下载测试过的 1.14 系列中最新的稳定版，并核对 SHA-256。
2. **添加订阅…**，填写订阅链接，或手动添加节点。只使用订阅里的节点；订阅自带的规则和策略组，可以在它的卡片上点“自带 N 条规则…”，预览后再导入。
3. **启动**内核。默认的策略组 `PROXY` 使用“自动选择”，也就是延迟最低的节点，想固定用某个节点就在“节点”页点它。国内网站和局域网直连，广告会被拦截，AI、YouTube 等服务可以单独选节点，其他流量走节点，见[默认的规则](guide.md#规则)。规则集在有节点后一两分钟内自动下载，在那之前国内网站也走节点。
4. 选择让哪些软件走代理。这两个开关也一直在“总览”里：
   - **系统代理**：对遵循系统设置的软件有效，不需要管理员权限。
   - **TUN 模式**：接管整台电脑的 IPv4 流量。第一次开启需要管理员密码，让内核以 root 身份运行，[安全说明](../SECURITY.md#内核权限)里有它的影响。先看[TUN 模式的限制](guide.md#tun-模式的限制)。
   - **只用代理端口**：两个都不开，只有自己把代理设为 `127.0.0.1:7890` 的软件会走代理。

左侧显示绿色的“运行中”和节点名称，就在正常工作。灰色表示没有接管流量，橙色表示流量没有经过节点。

以后云帆只在菜单栏里，没有 Dock 图标。帆船图标是实心时内核在运行，空心时没有运行。要开机就开始代理，在“设置 → 通用”中打开“登录时打开云帆”和“打开云帆时启动内核”。

### 下载不了内核

云帆会依次尝试系统代理、正在运行的内核和直接连接。无法访问 GitHub 时，先用其他代理软件打开系统代理，再点一次“下载并安装”。

也可以自己准备内核文件，例如用 Homebrew 安装后复制过去：

```bash
brew install sing-box
mkdir -p ~/Library/Application\ Support/io.github.myxiaoao.yunfan
cp "$(brew --prefix)/bin/sing-box" ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
```

然后重新打开云帆。文件名必须是 `sing-box`。云帆目前用 sing-box 1.14 测试，更早的版本可能不接受它生成的配置。

## 更新

云帆每天检查一次自己和内核的新版本，有新版本时通知一次。也可以在下面两处点“检查更新”，马上查一次。

- **云帆**：在“设置 → 通用 → 关于”中，有新版本时点“更新并重启”。它从 GitHub 下载新版本，核对后替换自己，再重新打开；原来在运行的内核会接着运行，连接断开几秒。没有更新成功时保持原样；新版本 90 秒内没有打开的，自动换回原来的版本并告诉你。

  也可以用 Homebrew：`brew upgrade --cask yunfan`。它会退出云帆，更新后再打开，代理中断十几秒；旧版本的 Homebrew 不会重新打开，要自己打开。`2026.12.27` 还没有“更新并重启”，要用 Homebrew 更新一次，或手动替换。
- **内核**：在“设置 → 内核和节点”中安装，连接会断开几秒，已授权的要再输入一次密码。新内核无法启动时会自动换回原来的版本。

## 卸载

1. 在“设置 → 通用”中关闭“登录时打开云帆”。
2. 如果把云帆用作局域网的网关，在“设置 → 端口和共享 → 局域网设备”中改回“关闭”，恢复系统的转发设置。
3. 用过 Tailscale 的，在“设置 → Tailscale”中点“退出登录…”，否则这台电脑会一直留在你的设备列表里。
4. 用过 TUN 模式的，在“设置 → 内核和节点”中点“撤销授权…”。否则能以 root 身份运行的内核会留在数据目录里。
5. 退出云帆。系统代理会随之关闭。
6. 删除应用：

   ```bash
   brew uninstall --cask yunfan          # 保留订阅、规则和设置
   brew uninstall --zap --cask yunfan    # 同时删除全部数据
   ```

   手动安装的，把 `Yunfan.app` 移到废纸篓；全部数据在 `~/Library/Application Support/io.github.myxiaoao.yunfan`，不再需要时一起删除。
