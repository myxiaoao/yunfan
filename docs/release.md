# 发布

给维护者看的步骤。目前全部手动进行，没有自动发布。

## 第一次公开之前

- [ ] 仓库改为公开。历史提交和作者邮箱会一起公开，先确认可以接受。
- [ ] 在仓库的 Settings → Security 中开启 Private vulnerability reporting，[SECURITY.md](../SECURITY.md) 用到它。
- [ ] 填写仓库的说明和 Topics，例如 `macos`、`proxy`、`sing-box`、`tun`、`rust`。
- [ ] 在 Settings → General → Social preview 中上传 `docs/images/social-preview.png`。
- [ ] 需要时加入 GitHub Actions，只用来打包，只在发布时运行：检查都在本地做过，不重复占用额度。`scripts/release.sh` 每次生成的 SHA-256 不同，cask 里要写实际上传的那一个。
- [ ] 用 issue 模板试着提一个问题，确认链接和标签可用。
- [ ] 在[TUN 模式的限制](guide.md#tun-模式的限制)中的两种网络上实测：系统 DNS 自动获取，以及有 IPv6 的网络。
- [ ] 找 5 个没有用过云帆的人，在自己的 Mac 上只看 README 安装。至少 4 个人能在 10 分钟内让浏览器从节点出去，再公开。
- [ ] 第一次发布完成后，删除 `README.md` 和 `README.zh-CN.md` 中“还没有发布”的提示。

## 发布一个版本

1. 修改 `app/nsh.json` 中的 `version`，并把 `build` 加 1。浏览器扩展有改动时，也修改 `extension/manifest.json` 中的版本。
2. 在 `CHANGELOG.md` 中写好这个版本的变化和日期。
3. 运行[全部检查](../CONTRIBUTING.md#检查)，包括需要真实内核的测试。GitHub 上没有自动检查。
4. 在新建的 macOS 用户里，从头走一遍：打开后自动出现窗口，下载内核，添加订阅，启动，打开系统代理和 TUN 模式，停止后网络正常，撤销授权，卸载。
5. 从上一个版本升级一次，升级时开着 TUN 模式。
6. 生成发布文件：

   ```bash
   scripts/release.sh
   ```

   它在 `target/release-<版本>/` 生成 zip 和校验值，并把版本号和 SHA-256 写进 `Casks/yunfan.rb`。**每次运行得到的 SHA-256 都不同，上传的必须是最后一次生成的文件。**

7. 提交，打 tag，推送：

   ```bash
   git add app/nsh.json CHANGELOG.md Casks/yunfan.rb
   git commit -m "chore(release): 0.1.0"
   git tag v0.1.0
   git push origin main v0.1.0
   ```

8. 创建 Release 并上传文件。不要标为预发布，否则云帆的新版本提醒查不到它：

   ```bash
   gh release create v0.1.0 target/release-0.1.0/* --title "云帆 0.1.0" --notes-file <说明文件>
   ```

9. 在另一台 Mac 或另一个用户下，按[安装说明](install.md)安装一次，确认能打开。

推送 cask 和上传文件之间，`brew install` 会因为找不到文件而失败，两步要接着做。

## Homebrew

安装定义在本仓库的 `Casks/yunfan.rb`，用户用 `brew tap` 指定仓库地址来使用，不需要另建仓库。

Homebrew 官方仓库只接受通过 Gatekeeper 检查的应用，云帆目前没有 Apple 开发者证书，所以不能提交到那里。cask 用 `postflight_steps` 去掉隔离标记，让没有公证的应用可以打开。

检查 cask 的写法：

```bash
brew style Casks/yunfan.rb
```

## 以后使用 Apple 开发者证书

加入 Apple Developer Program 后：

1. 用 `Developer ID Application` 证书签名，先签 `Contents/Helpers/yunfan`，再签应用，都要加 `--options runtime --timestamp`。
2. 用 `xcrun notarytool submit --wait` 公证，再用 `xcrun stapler staple` 附上结果。
3. 删除 cask 中的 `postflight_steps` 和对应的 `caveats`，以及文档中关于签名的说明。
