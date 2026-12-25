# 安装

需要 Apple 芯片的 Mac 和 macOS 14 或更高版本。

## 用 Homebrew 安装

```bash
brew tap myxiaoao/yunfan https://github.com/myxiaoao/yunfan
brew install --cask myxiaoao/yunfan/yunfan
```

它会把 `Yunfan.app` 放进“应用程序”，并把 `yunfan` 命令链接到 Homebrew 的 `bin` 目录。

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

1. 打开云帆。它没有 Dock 图标，点菜单栏的帆船图标 →“显示窗口”。
2. 在左侧点“下载并安装”，下载 sing-box 内核（约 30 MB）。云帆从 sing-box 的 GitHub 发布页下载最新的稳定版，并核对 SHA-256。
3. 在“订阅”页添加订阅链接，或手动添加节点。
4. 打开左上角的开关。
5. 选择让哪些流量走代理，在“设置 → 网络”中：
   - **TUN 模式**：接管整台电脑的流量。需要输入管理员密码，让内核以 root 身份运行，[安全说明](../SECURITY.md#内核权限)里有它的影响。
   - **系统代理**：只对遵循系统设置的软件有效，不需要管理员权限。
   - 都不开启时，只有自己把代理设为 `127.0.0.1:7890` 的软件会走代理。

### 下载不了内核

无法访问 GitHub 时，可以自己准备内核文件，例如用 Homebrew 安装后复制过去：

```bash
brew install sing-box
mkdir -p ~/Library/Application\ Support/io.github.myxiaoao.yunfan
cp "$(brew --prefix)/bin/sing-box" ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
```

然后重新打开云帆。文件名必须是 `sing-box`。云帆目前用 sing-box 1.14 测试，更早的版本可能不接受它生成的配置。

## 更新

- **云帆**：用 Homebrew 安装的执行 `brew upgrade --cask yunfan`。手动安装的，先退出云帆，再用新版本替换。更新时代理会中断。
- **内核**：云帆每天检查一次，有新版本时在“设置 → 内核”中安装。新内核无法启动时会自动换回原来的版本。

## 卸载

1. 在“设置 → 通用”中关闭“登录时打开云帆”。
2. 如果把云帆用作局域网的网关，在“设置 → 网络 → 局域网设备”中改回“关闭”，恢复系统的转发设置。
3. 退出云帆。系统代理会随之关闭。
4. 删除应用：

   ```bash
   brew uninstall --cask yunfan          # 保留订阅、规则和设置
   brew uninstall --zap --cask yunfan    # 同时删除全部数据
   ```

   手动安装的，把 `Yunfan.app` 移到废纸篓；全部数据在 `~/Library/Application Support/io.github.myxiaoao.yunfan`，不再需要时一起删除。
