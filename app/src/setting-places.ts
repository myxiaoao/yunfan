// Where each setting is, for the search among them.
import type { SettingsSection } from "./navigation";

export interface Place {
  name: string;
  section: SettingsSection;
  /** The title it is under. */
  group: string;
  /** What else people call it, and what it holds. */
  words: string;
}

const at = (section: SettingsSection, group: string, names: Record<string, string>): Place[] =>
  Object.entries(names).map(([name, words]) => ({ name, section, group, words }));

export const PLACES: Place[] = [
  ...at("network", "整台电脑", {
    "TUN 模式": "增强模式 虚拟网卡 全局 接管 vpn",
    "拦截 IPv6": "tun ipv6 v6",
    "使用公共 DNS": "tun 223.5.5.5 路由器 泄漏",
  }),
  ...at("network", "遵循代理设置的软件", {
    系统代理: "system proxy http socks",
    例外: "系统代理 绕过 bypass 不走代理 localhost",
    代理端口: "7890 port http socks5 混合端口",
    终端: "命令行 terminal https_proxy export 复制",
  }),
  ...at("network", "不同的网络", { 按网络切换: "wifi 公司 家里 路由器 自动 模式" }),
  ...at("sharing", "只给一部分软件", {
    固定线路的端口: "添加端口 密码 限速 规则",
    浏览器扩展: "chrome edge extension profile",
  }),
  ...at("sharing", "给其他设备", {
    局域网设备: "共享 网关 手机 电视 游戏机 lan allow",
    代理密码: "共享 用户名 认证",
  }),
  ...at("kernel", "内核", {
    内核版本: "sing-box 更新 升级 下载 安装",
    内核权限: "root 授权 撤销 管理员 密码",
  }),
  ...at("kernel", "节点", {
    节点故障时自动切换: "故障 转移 没有响应",
    测速: "延迟 网址 间隔 容差 url test",
  }),
  ...at("kernel", "高级", {
    "DNS、嗅探和 TUN": "直连 代理 doh 假 ip fakeip sniff 协议栈 mixed system gvisor mtu 网段 排除",
  }),
  ...at("general", "启动", {
    登录时打开云帆: "开机 自动启动 自启",
    打开云帆时启动内核: "开机 自动启动 自启",
  }),
  ...at("general", "显示", {
    外观: "深色 浅色 主题 dark light 颜色",
    字体: "font",
    菜单栏显示网速: "上传 下载 速度 托盘 图标",
  }),
  ...at("general", "关于", { 版本和报告问题: "云帆 新版本 更新 反馈 bug" }),
  ...at("tools", "AI 工具", {
    "命令行和 AI 工具": "mcp claude code yunfan 接入 安装命令 访问汇总",
  }),
  ...at("tools", "导入和备份", {
    从其他软件导入: "clash mihomo surge 配置 模块",
    备份: "恢复 导出 还原",
  }),
];
