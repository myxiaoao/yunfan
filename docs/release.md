# 发布

给维护者看的步骤。

版本号是发布的日期，例如 `2026.12.27`，月和日前面不补 0，只会变大。它不表示改动的大小，不兼容的变化写在更新日志里。修复只进 `main`，合并后就可以发布，不维护旧版本。一天只发一个版本；当天还要再发的，用下一天的日期。

## 还没有做的

- [ ] 在[TUN 模式的限制](guide.md#tun-模式的限制)中的两种网络上实测：系统 DNS 自动获取，以及有 IPv6 的网络。
- [ ] 找 5 个没有用过云帆的人，在自己的 Mac 上只看 README 安装。至少 4 个人能在 10 分钟内让浏览器从节点出去，再向更多人介绍。

## 发布一个版本

1. 修改 `Cargo.toml` 和 `app/nsh.json` 中的 `version`，并把 `app/nsh.json` 的 `build` 加 1。浏览器扩展有改动时，把 `extension/manifest.json` 中的版本也改成这一天。
2. 在 `CHANGELOG.md` 中写好这个版本的变化，标题是 `## [版本号]`，它会成为发布说明。
3. 运行[全部检查](../CONTRIBUTING.md#检查)，包括需要真实内核的测试。GitHub 上没有自动检查。
4. 用 `scripts/package.sh` 和 `scripts/install.sh` 从上一个版本升级一次，升级时开着 TUN 模式。`app/nsh-rust.lock` 有变化时一起提交，它记录应用用到的全部 crate 的版本，GitHub 上打包时用同样的版本。
5. 首次使用、授权或卸载有改动时，在新建的 macOS 用户里从头走一遍：打开后自动出现窗口，下载内核，添加订阅，启动，打开系统代理和 TUN 模式，停止后网络正常，撤销授权，卸载。
6. 提交并推送，再在 GitHub 上发布：

   ```bash
   git commit -am "chore(release): 2026.12.28"
   git push origin main
   gh workflow run release.yml -f publish=true
   ```

`.github/workflows/release.yml` 会打包，创建 tag 和 Release，上传文件，再把版本号和 SHA-256 写进 `main` 的 `Casks/yunfan.rb`。完成后运行 `git pull`，用 Homebrew 安装或更新一次，再从上一个版本里点一次“更新并重启”，确认都能打开。

不加 `-f publish=true` 时只打包，不发布，可以用来试改过的打包方式。

- 它在 `main` 上手动运行，不由 tag 触发：tag 触发的运行读不到其他 tag 存下的缓存。
- 缓存的是其他人的 crate，编译云帆本身和最后的链接每次都要重做。有缓存时大约能省三分之一的时间；一个星期没有用过的缓存会被 GitHub 删除，那一次就从头编译，大约 20 分钟。

Release 里的 `latest.json` 和 `Yunfan-<版本>-macos-aarch64.tar.gz` 给应用自己更新用，`zip` 给 Homebrew 和手动安装用，三样都不能少。

GitHub 上不能打包时，可以在本地运行 `scripts/release.sh`，它在 `target/release-<版本>/` 生成同样的文件，并改好 cask。**每次运行得到的 SHA-256 都不同，上传的必须是最后一次生成的文件。** 先用 `gh release create` 上传，再推送 cask；不要标为预发布，否则云帆查不到新版本。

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
