#!/usr/bin/env python3
"""Draws the pictures of docs/images, and in English of docs/images/en, from the interface over made-up
data. No kernel runs, and nothing of this Mac is shown. Needs `brew install webp`.
Usage: scripts/screenshots.py"""
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP, OUT = ROOT / "app", ROOT / "docs/images"

DATA = """
import { backend, connection } from "./stand-in";
const { state, options } = backend() as any;
const native = options.modules["app-native"];
const pick = (m: string) =>
  new Proxy({}, { get: (_t, k) => async (...a: unknown[]) => native[`${m}.${String(k)}`]?.(...a) }) as any;
const NODES = [
  ["香港 01", "HK", "Hong Kong", 38], ["香港 02", "HK", "Hong Kong", 46], ["东京 01", "JP", "Tokyo", 62],
  ["东京 02", "JP", "Tokyo", 71], ["新加坡 01", "SG", "Singapore", 84], ["首尔 01", "KR", "Seoul", 93],
  ["洛杉矶 01", "US", "Los Angeles", 168], ["法兰克福 01", "DE", "Frankfurt am Main", 231], ["伦敦 01", "GB", "London", 246],
] as const;
const tag = (i: number) => `${i % 3 === 2 ? "备用" : "主力"} / ${NODES[i]![0]}`;
const all = NODES.map((n, i) => ({ name: tag(i), delay: n[3] }));
const group = (name: string, now: string, members: any[], selectable = true) =>
  ({ name, now, members, selectable, bySpeed: false, locked: false, takesNodes: members.some((m) => m.name.includes(" / ")) });
state.groups = [
  group("PROXY", "节点选择", [{ name: "节点选择" }, { name: "自动选择" }, { name: "DIRECT" }]),
  group("节点选择", tag(3), all),
  group("自动选择", tag(0), all.slice(0, 4), false),
];
state.exits = NODES.map((n, i) => ({
  node: tag(i), ip: `203.0.113.${i + 1}`, country: n[1], city: n[2], unknown: [], at: 1798000000000,
  works: n[1] === "HK" ? ["Netflix", "YouTube Premium"] : ["ChatGPT", "Claude", "Netflix", "TikTok", "YouTube Premium"],
  refused: n[1] === "HK" ? ["ChatGPT", "Claude", "TikTok"] : [],
}));
const rule = (label: string, value: string, note: string, group: string, target: string, hits: number) => ({
  key: `${label} ${value}`, label, value, note, group, target, hits, on: true, lastHit: 1798000000000,
  simple: { kind: "domain_suffix", value },
});
state.rules = [
  rule("域名", "nas.example.com", "家里的 NAS", "自己的设备", "DIRECT", 326),
  rule("IP", "192.0.2.0/24", "办公室", "自己的设备", "DIRECT", 41),
  rule("规则集", "ai", "ChatGPT、Claude 等", "AI", "节点选择", 1842),
  rule("软件", "Code Helper", "编辑器插件", "AI", "节点选择", 275),
  rule("规则集", "ads", "", "广告拦截", "REJECT", 9310),
  rule("域名包含", "tracker", "统计脚本", "广告拦截", "REJECT", 604),
  rule("规则集", "cn", "国内网站", "国内", "DIRECT", 28_417),
  rule("规则集", "cn-ip", "国内 IP", "国内", "DIRECT", 6_022),
  { ...rule("其他流量", "", "", "国内", "PROXY", 0), key: "final", simple: null },
];
state.ruleGroups = [
  { name: "自己的设备", detail: "不经过代理", on: true }, { name: "AI", detail: "", on: true },
  { name: "广告拦截", detail: "导入的模块", on: false }, { name: "国内", detail: "", on: true },
];
const HOSTS = [
  ["github.com", "Git", 3, "规则集 github", 48_200, 912_000], ["api.openai.com", "Code Helper", 3, "规则集 ai", 21_400, 186_000],
  ["www.youtube.com", "Google Chrome", 3, "其他流量", 9_100, 4_820_000], ["registry.npmjs.org", "node", 0, "其他流量", 4_800, 1_240_000],
  ["www.baidu.com", "Safari", -1, "规则集 cn", 2_100, 38_000], ["music.163.com", "NeteaseMusic", -1, "规则集 cn", 3_300, 640_000],
  ["nas.example.com", "Finder", -1, "域名", 12_000, 2_300_000], ["en.wikipedia.org", "Safari", 3, "其他流量", 2_700, 96_000],
] as const;
const connections = HOSTS.map(([host, process, node, by, upload, download], i) => ({
  ...connection, id: `c${i}`, host: `${host}:443`, process, processPath: `/Applications/${process}`, rule: by,
  chain: node < 0 ? ["DIRECT"] : [tag(node), "节点选择", "PROXY"], upload, download,
  start: new Date(Date.now() - (i + 1) * 47_000).toISOString(), uploadTotal: upload * 9, downloadTotal: download * 11,
}));
const sum = (key: "upload" | "download") => connections.reduce((s, c) => s + c[key], 0);
state.poll = () => ({
  upload: sum("upload") * 9, download: sum("download") * 11,
  uploadRate: sum("upload"), downloadRate: sum("download"), connections,
});
const day = (back: number, download: number) => {
  const at = new Date(Date.now() - back * 86_400_000);
  const two = (n: number) => String(n).padStart(2, "0");
  return moved(`${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`, download, download / 14);
};
const moved = (name: string, download: number, upload: number) => ({ name, download: download * 1e6, upload: upload * 1e6 });
state.traffic = () => ({
  download: 5_240e6, upload: 412e6,
  days: [day(6, 3100), day(5, 6020), day(4, 1450), day(3, 3260), day(2, 5110), day(1, 2380), day(0, 5240)],
  nodes: [
    moved(tag(3), 2610, 190), moved("DIRECT", 1480, 96), moved(tag(0), 742, 61), moved(tag(6), 214, 30), moved(tag(4), 96, 12),
  ],
  programs: [
    moved("Google Chrome", 2180, 120), moved("Safari", 1105, 64), moved("Git", 702, 88), moved("NeteaseMusic", 640, 18),
    moved("Code Helper", 412, 96),
  ],
});
state.ports = [
  { port: 7901, target: tag(6), note: "工作用的浏览器", rules: [], user: "", down: 0, up: 0 },
  { port: 7902, target: tag(2), note: "下载", rules: [], user: "me", down: 50, up: 10 },
];
state.subscriptions = state.subscriptions.map((s: any) => ({
  ...s, name: "主力", used: 42e9, total: 100e9, expire: Date.now() + 30 * 86_400_000, updated: Date.now() - 3_600_000,
}));
state.groups.push(group("流媒体", tag(4), all), group("GitHub", "DIRECT", [{ name: "DIRECT" }, { name: "节点选择" }]));
Object.assign(state.settings, { tun: true, authorized: true, language: "LANGUAGE" });
state.update = { installed: "1.14.11", latest: "1.14.11", newer: false };
native["Kernel.test"] = () => {};
native["Ports.targets"] = () => ["DIRECT", "PROXY", ...all.map((n) => n.name)];
native["Rules.targets"] = () => ["DIRECT", "REJECT", "PROXY", "节点选择", "自动选择"];
"""

# The speeds of the last minute, as if the window had been open for it.
MINUTE = """state<Rate[]>(Array.from({ length: 58 }, (_, i) => {
  const wave = 0.55 + 0.3 * Math.sin(i / 5) + 0.15 * Math.sin(i / 1.7);
  return { at: Date.now() - (58 - i) * 1000, down: 9.8e6 * wave, up: 4e5 * (1.1 - wave) };
}))"""

# The same data for the English pictures.
ENGLISH = {
    "香港": "Hong Kong", "东京": "Tokyo", "新加坡": "Singapore", "首尔": "Seoul", "洛杉矶": "Los Angeles",
    "法兰克福": "Frankfurt", "伦敦": "London", "备用": "Backup", "主力": "Main", "流媒体": "Streaming", "节点选择": "Select",
    "自动选择": "Auto", "域名包含": "Domain contains", "域名": "Domain", "规则集": "Rule set", "软件": "App",
    "其他流量": "Other traffic", "家里的 NAS": "NAS at home", "办公室": "Office", "自己的设备": "My devices",
    "ChatGPT、Claude 等": "ChatGPT, Claude and more", "编辑器插件": "Editor plug-ins", "广告拦截": "Ad blocking",
    "统计脚本": "Tracking scripts", "国内网站": "Sites in China", "国内 IP": "IPs in China", "国内": "China",
    "不经过代理": "Without the proxy", "导入的模块": "Imported module", "工作用的浏览器": "Browser for work", "下载": "Downloads",
}

SHOTS = """
import { open, test } from "nsh/test";
for (const scheme of ["light", "dark"] as const) {
  test(scheme, async () => {
    const app = await open("./src/Preview.tsx", { width: 1280, height: 830 } as never);
    await app.setColorScheme(scheme);
    const shot = async (name: string) => {
      await app.wait(500);
      await app.screenshot(`OUT/${name}-${scheme}.png`);
    };
    await app.press("id:toggle");
    await app.waitFor("id:way-node");
    await app.hover("id:page-overview");
    await app.wait(1200);
    await shot("overview");
    await app.press("id:page-nodes");
    await app.waitFor("id:group-节点选择");
    await app.hover("id:page-nodes");
    await shot("nodes");
    await app.press("id:page-connections");
    await shot("connections");
    await app.press("id:page-rules");
    await shot("rules");
    await app.press("id:page-settings");
    await shot("settings");
  });
}
"""


def in_english(text):
    for word in sorted(ENGLISH, key=len, reverse=True):
        text = text.replace(word, ENGLISH[word])
    return text


def stub():
    """The stand-in of the tests for the Rust side, with the data of the pictures, as a module."""
    modules = sorted(set(re.findall(r'"([A-Z]\w+)\.\w+":', (APP / "stand-in.ts").read_text())))
    return DATA + "\n".join(f'export const {m} = pick("{m}");' for m in modules)


def draw(language, out, translate):
    with tempfile.TemporaryDirectory() as folder:
        mock = Path(folder)
        for name in ("src", "locales"):
            shutil.copytree(APP / name, mock / name)
        for name in ("theme.json", "icon.svg"):
            shutil.copy(APP / name, mock)
        (mock / "src/stand-in.ts").write_text(translate((APP / "stand-in.ts").read_text()))
        # An app of its own: the installed one and its data stay out of it.
        meta = json.loads((APP / "nsh.json").read_text())
        for key in ("dependencies", "localizedNames", "macos", "application", "schemes"):
            meta.pop(key, None)
        (mock / "nsh.json").write_text(json.dumps(meta | {"id": "local.yunfan.screenshots", "name": "YunfanScreenshots"}))
        for file in (mock / "src").rglob("*.ts*"):
            file.write_text(file.read_text().replace('from "app-native"', 'from "./stub"'))
        # A picture is taken once all is still, which the boat and the chart never are.
        motion = mock / "src/ui/motion.ts"
        moving = 'const isWatched = () => lifecycle() !== "background" && !reduceMotion();'
        assert moving in motion.read_text()
        motion.write_text(motion.read_text().replace(moving, "const isWatched = () => false;"))
        # Nor does it wait a minute for the speeds of one.
        rates = mock / "src/rates.ts"
        empty = "state<Rate[]>([])"
        assert empty in rates.read_text()
        rates.write_text(rates.read_text().replace(empty, MINUTE))
        quiet = "export const notify = (..._: unknown[]) => {};\nexport const askToNotify = async () => {};\n"
        (mock / "src/notify.ts").write_text(quiet)
        (mock / "src/stub.ts").write_text(translate(stub()).replace("LANGUAGE", language))
        (mock / "App.tsx").write_text((mock / "src/Preview.tsx").read_text().replace('"./', '"./src/'))
        drawn = mock / "drawn"
        drawn.mkdir()
        shots = translate(SHOTS).replace("OUT", str(drawn))
        (mock / "shots.test.tsx").write_text(shots)
        subprocess.run(["nsh", "test", "shots.test.tsx", "--target", "macos", "--headless"], cwd=mock, check=True)
        # A tenth of a PNG: the repository keeps every version. Without the profile the colors would be paler.
        out.mkdir(parents=True, exist_ok=True)
        for png in drawn.glob("*.png"):
            webp = ["-q", "90", "-sharp_yuv", "-metadata", "icc", png, "-o", out / f"{png.stem}.webp"]
            subprocess.run(["cwebp", "-quiet", *webp], check=True)


def main():
    draw("zh", OUT, str)
    draw("en", OUT / "en", in_english)


main()
