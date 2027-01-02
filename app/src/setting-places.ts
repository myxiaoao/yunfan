// Where each setting is, for the search among them.
import { t, type TranslationKey } from "./i18n";
import type { SettingsSection } from "./navigation";

export interface Place {
  name: TranslationKey;
  section: SettingsSection;
  /** The title it is under. */
  group: TranslationKey;
  /** What else people call it, and what it holds, in both languages. */
  words: string;
}

const at = (section: SettingsSection, group: TranslationKey, names: Partial<Record<TranslationKey, string>>): Place[] =>
  Object.entries(names).map(([name, words]) => ({ name: name as TranslationKey, section, group, words }));

export const PLACES: Place[] = [
  ...at("network", "settingsPage.wholeMac", {
    "settingsPage.tun": "增强模式 虚拟网卡 全局 接管 vpn",
    "settingsPage.blockIpv6": "tun ipv6 v6",
    "settingsPage.publicDns": "tun 223.5.5.5 路由器 泄漏",
  }),
  ...at("network", "settingsPage.followers", {
    "settingsPage.systemProxy": "system proxy http socks",
    "settingsForms.exceptions": "系统代理 绕过 bypass 不走代理 localhost",
    "settingsForms.port": "7890 port http socks5 混合端口",
    "settingsForms.terminal": "命令行 terminal https_proxy export 复制",
  }),
  ...at("network", "networksGroup.title", { "networksGroup.byNetwork": "wifi 公司 家里 路由器 自动 模式" }),
  // Under the title that is also there while it is off.
  ...at("tailscale", "tailscale.title", {
    "tailscale.join": "tailnet headscale wireguard 组网 异地 内网 nas 登录",
    "tailscale.ports": "tailscale 远程控制 屏幕共享 vnc rustdesk ssh 端口 连入 开放",
    "tailscale.files": "tailscale taildrop 传文件 下载 隔空投送 手机 照片 airdrop send downloads",
    "tailscale.routes": "tailscale 子网路由 内网 网段 subnet routes accept",
    "tailscale.networks": "tailscale 子网 内网 nas 路由 subnet routes",
    "tailscale.exit": "tailscale 手机 出口 上网 exit node",
    "tailscale.server": "headscale 自建",
    "tailscale.direct": "tailscale 直连 端口转发 路由器 中继 derp listen port forward udp",
    "tailscale.relay": "tailscale 中继 derp 代理 节点 慢 relay proxy dialer",
    "gateway.keepAwake": "tailscale 睡眠 休眠 唤醒 sleep awake",
  }),
  ...at("sharing", "portsGroup.title", {
    "portsGroup.ports": "添加端口 密码 限速 规则",
    "settingPlaces.extension": "chrome edge extension profile",
  }),
  ...at("sharing", "lanGroup.title", {
    "lanGroup.devices": "共享 网关 手机 电视 游戏机 lan allow",
    "lanGroup.login": "共享 用户名 认证",
  }),
  ...at("kernel", "settingsPage.kernelGroup", {
    "settingPlaces.kernelVersion": "sing-box 更新 升级 下载 安装",
    "settingsPage.permission": "root 授权 撤销 管理员 密码",
  }),
  ...at("kernel", "settingsPage.nodes", {
    "settingsPage.autoSwitch": "故障 转移 没有响应",
    "settingsPage.delayWay": "测速 往返 握手 统一延迟 unified delay rtt handshake",
    "settingsForms.delayTest": "延迟 网址 间隔 容差 url test",
  }),
  ...at("kernel", "settingsPage.advanced", {
    "settingsForms.names": "hosts dns 内网 公司 域名 解析 ip nas internal company",
    "settingsForms.kernel": "直连 代理 doh 假 ip fakeip sniff 协议栈 mixed system gvisor mtu 网段 排除",
  }),
  ...at("general", "settingsPage.startup", {
    "settingsPage.openAtLogin": "开机 自动启动 自启",
    "settingsPage.autoStart": "开机 自动启动 自启",
  }),
  ...at("general", "settingsPage.display", {
    "settingsPage.language": "语言 中文 英文 english chinese language",
    "settingsPage.appearance": "深色 浅色 主题 dark light 颜色",
    "settingsPage.font": "font",
    "settingsPage.traySpeed": "上传 下载 速度 托盘 图标",
  }),
  ...at("general", "globalKeys.title", {
    "globalKeys.title": "热键 hotkey 键盘 组合键 切换 启动 停止",
  }),
  ...at("general", "settingsPage.about", { "settingPlaces.version": "云帆 新版本 更新 反馈 bug" }),
  ...at("tools", "settingsPage.aiTools", {
    "agentRow.title": "mcp claude code yunfan 接入 安装命令 访问汇总",
  }),
  ...at("tools", "settingsPage.data", {
    "importRow.title": "clash mihomo surge 配置 模块",
    "backupRow.title": "恢复 导出 还原",
    "webdav.title": "云 网盘 坚果云 nextcloud 服务器 同步 自动备份",
  }),
];

/** What a search finds a setting by: also what it is called in the other language. */
export const wordsOf = (place: Place) =>
  [...["en", "zh"].flatMap((locale) => [t(place.name, { locale }), t(place.group, { locale })]), place.words].join(" ");
