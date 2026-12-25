# 安全

## 报告漏洞

请不要在公开的 issue 里描述安全问题。在 GitHub 仓库的 **Security → Report a vulnerability** 中私下报告，写明版本、影响和重现步骤。日志和配置里有订阅链接、密码和访问记录，附上之前先删掉。

只有最新版本会得到安全修复。

## 内核权限

使用 TUN 模式和按软件分流，需要内核以 root 身份运行。授权后，内核文件的所有者变为 `root:admin`，权限为 `4750`（setuid）。

这意味着**本机管理员账户下的任何程序，都能以 root 身份运行这个内核，并让它使用任意配置**。云帆只在用户点“授权…”、开启 TUN 模式，或更新已授权的内核时请求密码。不接受这个风险的话，只使用系统代理，不要授权。

撤销授权：

```bash
sudo chown "$USER":staff ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
chmod 755 ~/Library/Application\ Support/io.github.myxiaoao.yunfan/sing-box
```

## 内核的来源

云帆只从 `github.com/SagerNet/sing-box` 的发布页下载内核，并用 GitHub 提供的 SHA-256 核对。没有校验值或校验不通过时不会安装。

## 对外开放的入口

以下入口默认都是关闭的，或只接受本机连接：

| 入口 | 默认 | 谁能连接 |
| --- | --- | --- |
| 代理端口 `127.0.0.1:7890` | 内核运行时打开 | 本机的程序 |
| 固定线路的端口 | 没有 | 本机的程序，可以设密码 |
| 内核的控制接口 | 内核运行时打开 | 本机的程序，要有每次启动随机生成的密钥 |
| 命令行和 AI 工具 | 关闭 | 当前用户的程序，见[说明](docs/agent.md#边界) |
| 局域网共享和网关 | 关闭 | 同一局域网的设备，可以给代理设密码，见[说明](docs/lan.md) |

## 密码和订阅链接

它们保存在 `~/Library/Application Support/io.github.myxiaoao.yunfan`，没有加密，只有当前用户能读取。导出的备份同样包含它们，不要发给别人。

## 应用的签名

发布包只有本地签名，没有经过 Apple 公证。见[安装说明](docs/install.md#关于签名)。
