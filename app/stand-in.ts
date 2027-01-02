// Stands in for the Rust side, in the tests and in the pictures of the docs. The types that `nsh check` makes
// of the Rust sources hold for it, so a method or a field that changes there has to change here.
import type * as Rust from "app-native";
import type {
  AppRelease,
  BackupEntry,
  Found,
  HostShare,
  Condition,
  Connection,
  Covered,
  DelayTest,
  Device,
  Exit,
  Failure,
  GatewayState,
  Group,
  History,
  ImportReport,
  KernelOptions,
  LogLine,
  Lost,
  Network,
  NetworkCheck,
  Node,
  NodeFilter,
  Policy,
  Port,
  Proposal,
  Rule,
  RuleGroup,
  RuleSet,
  SetSource,
  SettingsState,
  Snapshot,
  Subscription,
  Switch,
  TrafficSummary,
  UpdateState,
  Visit,
} from "app-native";

type Module = keyof typeof Rust;
type Call = { [M in Module]: `${M}.${keyof (typeof Rust)[M] & string}` }[Module];
type Answer<F> = F extends (...args: infer A) => infer R ? (...args: A) => R | Awaited<R> : never;
/** Every method the interface can call, by the names that `open` knows them by. */
export type Native = {
  [C in Call]: C extends `${infer M extends Module}.${infer F}`
    ? F extends keyof (typeof Rust)[M]
      ? Answer<(typeof Rust)[M][F]>
      : never
    : never;
};

/** What the Rust side holds in a test. */
interface State {
  groups: Group[];
  subscriptions: Subscription[];
  settings: SettingsState;
  options: KernelOptions;
  delayTest: DelayTest;
  policies: Policy[];
  ruleSets: RuleSet[];
  update: UpdateState;
  release: AppRelease | null;
  /** Whether the menu bar says that the kernel runs, and what stands beside that. */
  menuBar: string;
  mode: string;
  /** Where the last rule leads, and global mode. */
  mainWay: string;
  ports: Port[];
  devices: Device[];
  gateway: GatewayState;
  networks: Network[];
  tailnet: Rust.TailscaleState;
  /** What was open to the devices of a network before this Mac left it, which Rust gives back once it is there again. */
  putAway: Partial<Rust.SettingsState>;
  /** The ports of this Mac that devices in it were refused. */
  askedPorts: Rust.AskedPort[];
  /** The devices that came to it. */
  arrived: string[];
  received: Rust.ReceivedFile[];
  tailnetDevices: Rust.TailnetDevice[];
  /** The way to a device of these; the others do not answer. */
  tailnetLinks: Record<string, Rust.TailnetLink>;
  /** Whether this Mac has a public address for it. */
  hasIpv6: boolean;
  router: string | null;
  exits: Exit[];
  found: ImportReport;
  /** What an AI tool wants to change. */
  proposal: Proposal | null;
  names: string;
  /** What a connection ended over. */
  failure: Failure | null;
  /** The last tests of the nodes. */
  history: History[];
  /** The rules that never match. */
  covered: Covered[];
  /** What comes of opening a site, when it is not that it opens. */
  visits: Record<string, Visit>;
  /** What was changed for other programs. */
  done: string[];
  /** What each look at the kernel asked for. */
  polls: string[];
  /** The kernel's starts and stops. */
  calls: string[];
  logs: LogLine[];
  problems: LogLine[];
  closed: Connection[];
  check: NetworkCheck;
  /** The nodes that do not answer; `null` without a network. */
  failing: string[] | null;
  /** The chosen nodes that are gone. */
  lost: Lost[];
  /** Whether the nodes that were left answer again. */
  answers: boolean;
  traffic: (days: number) => TrafficSummary;
  /** What moved by the host today. */
  hosts: HostShare[];
  /** The version of the app that did not open. */
  wentBack: string | null;
  backups: BackupEntry[];
  webdav: Rust.WebdavPlace;
  /** The password of the file that is chosen, or empty. */
  lockedBy: string;
  /** What the QR codes of a picture hold; `null` when it has none. */
  inPicture: Found | null;
  rules: Rule[];
  ruleGroups: RuleGroup[];
  openAtLogin: boolean;
  /** Whether something else set the system's proxy. */
  proxyTaken: boolean;
  /** Whether the system's DNS server is the router. */
  asksRouter: boolean;
  denied: boolean;
  /** Whether no other Yunfan runs. */
  isOnly: boolean;
  poll: () => Snapshot | null;
}

const NO_PICTURE = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/%3E";

export const connection: Connection = {
  id: "c1",
  host: "a.example:443",
  process: "curl",
  processPath: "/usr/bin/curl (me)",
  app: "",
  chain: ["HK", "PROXY"],
  rule: "final",
  start: "2026-01-02T03:04:05Z",
  end: null,
  source: "198.18.0.1:50000",
  address: "",
  network: "tcp",
  upload: 0,
  download: 2048,
  uploadTotal: 10,
  downloadTotal: 4096,
};

export const node = (name: string, protocol: string): Node => ({ name, protocol, key: name, hidden: false, chain: [] });

const tailnetDevice = (title: string, n: number): Rust.TailnetDevice => ({
  name: `${title}.home.example`,
  title,
  host: title,
  own: n === 1,
  online: n < 3,
  active: n === 2,
  addresses: [`100.64.0.${n}`, `fd7a:115c:a1e0::${n}`],
  os: n === 3 ? "iOS" : "macOS",
  user: "me@mail.example",
  shared: false,
  exit: false,
  received: 2048,
  sent: 1024,
  todaySent: 0,
  todayReceived: 0,
  target: "",
  expired: false,
  expires: "2099-01-02T03:04:05Z",
  seen: n === 3 ? "2026-01-02T03:04:05Z" : "",
  last: null,
});

/** The state of a new Rust side, and the options for `open` that put it in the place of the real one. */
export function backend() {
  const state: State = {
    groups: [
      {
        name: "PROXY",
        selectable: true,
        bySpeed: false,
        locked: false,
        takesNodes: false,
        now: "NODE",
        members: [{ name: "NODE" }, { name: "DIRECT" }],
      },
      {
        name: "NODE",
        selectable: true,
        bySpeed: false,
        locked: false,
        takesNodes: true,
        now: "A / HK",
        members: [{ name: "A / HK" }, { name: "A / JP" }],
      },
      {
        name: "AUTO",
        selectable: false,
        bySpeed: false,
        locked: false,
        takesNodes: true,
        now: "A / HK",
        members: [{ name: "A / HK" }],
      },
    ],
    subscriptions: [
      {
        id: "1",
        name: "A",
        host: "a.example",
        manual: false,
        failures: 0,
        enabled: true,
        interval: 1440,
        used: 1024,
        total: 2048,
        rules: 0,
        groups: 0,
        broughtIn: false,
        notices: [],
        nodes: [node("HK", "vless"), { ...node("旧节点", "ssr"), key: null, issue: "不支持 ssr 协议" }],
      },
    ],
    settings: {
      tun: false,
      blockIpv6: true,
      publicDns: false,
      autoStart: false,
      traySpeed: false,
      systemProxy: false,
      bypass: ["localhost"],
      font: "",
      appearance: "system",
      language: "system",
      port: 7890,
      ruleSetMinutes: 1440,
      autoSwitch: false,
      delayConnects: false,
      agent: "off",
      agentUsage: false,
      share: "off",
      shareUser: "",
      addresses: ["192.168.1.5"],
      forwarding: false,
      keepAwake: true,
      authorized: false,
      tailscale: false,
      tailscaleServer: "",
      tailscaleRoutes: false,
      tailscalePorts: [],
      tailscaleOnly: [],
      tailscaleNetworks: [],
      tailscaleExit: false,
      tailscaleDirectPort: null,
      tailscaleRelay: "",
      tailscaleAwake: true,
    },
    options: {
      directDns: "https://223.5.5.5/dns-query",
      proxyDns: null,
      realIp: ["+.lan"],
      sniff: true,
      tunStack: "mixed",
      tunMtu: 1500,
      tunExclude: [],
    },
    delayTest: { url: "https://t.example", interval: 300, tolerance: 20 },
    policies: [
      { name: "PROXY", choice: "user", members: ["NODE", "DIRECT"], nodes: null, locked: false },
      {
        name: "NODE",
        choice: "user",
        members: [],
        nodes: { pattern: "", subscriptions: [], countries: [], services: [] },
        locked: false,
      },
    ],
    ruleSets: [
      { name: "cn", url: "https://a.example/cn.srs", updated: Date.parse("2026-01-02T03:04:00"), failures: 0 },
      { name: "ads", url: "https://a.example/ads.srs", error: "下载失败", failures: 1 },
      { name: "own", url: null, text: "# mine\n+.a.example\nb.example", failures: 0 },
    ],
    update: { installed: "1.0.0", latest: "1.0.0", newer: false },
    release: null,
    menuBar: "",
    mode: "rule",
    mainWay: "PROXY",
    ports: [],
    devices: [],
    gateway: {
      address: "192.168.1.5",
      mask: "255.255.255.0",
      router: "192.168.1.1",
      leased: true,
      wifi: false,
      ipv6: false,
      forwards: true,
      answers: true,
      awake: true,
      plugged: true,
    },
    networks: [],
    tailnet: { state: "login", login: "https://login.example/a/1", network: "", entered: "" },
    putAway: {},
    askedPorts: [],
    arrived: [],
    received: [],
    tailnetDevices: [tailnetDevice("mac", 1), tailnetDevice("nas", 2), tailnetDevice("phone", 3)],
    hasIpv6: false,
    tailnetLinks: { nas: { direct: true, via: "192.168.1.9:41641", delay: 4.6 } },
    router: "00:1b:0c:0d:0e:01",
    exits: [],
    found: {
      name: "other",
      ruleGroup: "other",
      picksByName: false,
      nodes: 2,
      follows: false,
      rest: null,
      subscriptions: [],
      groups: [{ name: "Mine", choice: "user", members: ["HK", "JP"] }],
      sets: [],
      rules: 45,
      ruleList: Array.from({ length: 45 }, (_, i) => ({ what: `域名 r${i}.example`, target: i ? "Mine" : "REJECT" })),
      known: 1,
      replaces: false,
      reorders: false,
      skipped: Array.from({ length: 7 }, (_, i) => ({ what: `SCRIPT,${i}`, why: "不支持 SCRIPT 规则" })),
    },
    proposal: null,
    names: "",
    failure: null,
    history: [],
    covered: [],
    visits: {},
    done: [],
    polls: [],
    calls: [],
    logs: [
      { date: "2026-01-02", time: "10:00:00", level: "INFO", id: "", after: "", message: "sing-box started" },
      { date: "2026-01-02", time: "10:00:01", level: "ERROR", id: "12345", after: "5.0s", message: "dial timeout" },
    ],
    problems: [{ date: "2026-01-01", time: "09:00:00", level: "ERROR", id: "", after: "", message: "last week" }],
    closed: [],
    check: {
      verdict: "node",
      local: { asked: 6, lost: 0, average: 18, jitter: 3 },
      node: { asked: 6, lost: 3, average: 900, jitter: 240 },
    },
    failing: [],
    lost: [],
    answers: false,
    traffic: (days) => ({
      upload: 1024,
      download: 4096 * days,
      nodes: [{ name: "A / HK", upload: 1024, download: 4096 }],
      programs: Array.from({ length: 14 }, (_, i) => ({ name: `app${i}`, upload: 0, download: 2048 - i })),
      days: [{ name: "2026-01-02", upload: 1024, download: 4096 }],
    }),
    hosts: [],
    wentBack: null,
    webdav: { url: "", user: "", hours: null, done: null, error: null, failures: 0 },
    backups: [{ time: Date.parse("2026-01-02T03:04:00"), rules: 2, subscriptions: 1 }],
    lockedBy: "",
    inPicture: null,
    rules: [
      {
        key: "0",
        label: "域名",
        value: "a.example",
        target: "DIRECT",
        note: "the office",
        group: "Own",
        hits: 12_345,
        on: true,
        lastHit: Date.parse("2026-01-02T03:04:00"),
        simple: { kind: "domain_suffix", value: "a.example" },
      },
      {
        key: "1",
        label: "规则集",
        value: "cn",
        target: "DIRECT",
        note: "",
        group: "Own",
        hits: 0,
        on: true,
        simple: null,
      },
      {
        key: "final",
        label: "其他流量",
        value: "",
        target: "PROXY",
        note: "",
        group: "Rest",
        hits: 0,
        on: true,
        simple: null,
      },
    ],
    ruleGroups: [
      { name: "Own", detail: "my machines", on: true },
      { name: "Rest", detail: "", on: true },
    ],
    openAtLogin: false,
    proxyTaken: false,
    asksRouter: false,
    denied: false,
    isOnly: true,
    poll: () => ({ upload: 10, download: 4096, uploadRate: 0, downloadRate: 0, connections: [connection] }),
  };
  const find = (id: string) => state.subscriptions.find((s) => s.id === id)!;
  const read = () => {
    if (!state.inPicture) throw new Error("图片里没有找到二维码");
    return state.inPicture;
  };
  const leaveTailnet = () => {
    const { tailscalePorts, tailscaleOnly, tailscaleNetworks, tailscaleExit } = state.settings;
    state.putAway = { tailscalePorts, tailscaleOnly, tailscaleNetworks, tailscaleExit };
    const nothing = { tailscalePorts: [], tailscaleOnly: [], tailscaleNetworks: [], tailscaleExit: false };
    Object.assign(state.settings, nothing);
    state.tailnet = { state: "login", login: "https://login.example/a/1", network: "", entered: "" };
  };
  const native: Native = {
    "Kernel.isOnly": () => state.isOnly,
    "Kernel.start": () => void state.calls.push(state.settings.tun ? "start tun" : "start"),
    "Kernel.stop": () => void state.calls.push("stop"),
    "Kernel.terminate": () => void state.calls.push("terminate"),
    "Kernel.cleanUp": () => void state.calls.push("clean up"),
    "Kernel.poll": (listed: boolean, onlyAlive: boolean) => {
      state.polls.push(onlyAlive ? "alive" : "all");
      const next = state.poll();
      if (onlyAlive || !next) return null;
      return listed ? next : { ...next, connections: [] };
    },
    "Kernel.memory": () => ({
      app: 82 * 2 ** 20,
      kernel: state.calls.some((c) => c.startsWith("start")) ? 41 * 2 ** 20 : null,
      kernelWithShared: state.settings.tun,
    }),
    "Kernel.mode": () => state.mode,
    "Kernel.mainWay": (mode: string) => (mode === "direct" ? "DIRECT" : state.mainWay),
    "Kernel.groups": () => state.groups,
    "Kernel.select": (group: string, now: string) => {
      state.groups = state.groups.map((g) => (g.name === group ? { ...g, now } : g));
    },
    "Kernel.test": (group) => {
      // The one at start finds the nodes silent, a later one finds the second.
      const delay = (i: number) => (group === null ? 0 : 100 * i);
      state.groups = state.groups.map((g) =>
        g.name === (group ?? "NODE") ? { ...g, members: g.members.map((m, i) => ({ ...m, delay: delay(i) })) } : g,
      );
    },
    "Kernel.logs": (search: string) => state.logs.filter((l) => `${l.id} ${l.message}`.includes(search)),
    "Kernel.visit": (host: string) => {
      state.calls.push(`visit ${host}`);
      return state.visits[host] ?? { condition: "cn", way: ["DIRECT"], delay: 42, problem: "", reason: "" };
    },
    "Settings.names": () => state.names,
    "Settings.setNames": (text: string) => {
      if (text.includes("wrong")) throw new Error("第 1 行：缺少 IP");
      state.names = text;
    },
    "Settings.report": () => "Yunfan 0.1.0, <host>",
    "Kernel.logNumber": () => "12345",
    "Kernel.history": () => state.history,
    "Kernel.failureOf": () => state.failure,
    "Rules.covered": () => state.covered,
    "Kernel.problems": () => state.problems,
    "Kernel.journal": () => [
      { date: "2026-01-02", time: "10:00:02", level: "INFO", id: "", after: "", message: "内核已启动" },
    ],
    "Kernel.closed": () => state.closed,
    "Kernel.clearClosed": () => {
      state.closed = [];
    },
    "Kernel.failingNodes": () => state.failing,
    "Kernel.checkNetwork": (node: string) => {
      state.calls.push(`check ${node}`);
      return state.check;
    },
    "Kernel.setMode": (mode: string) => {
      state.mode = mode;
    },
    "Kernel.noteFailure": (node: string) => void state.calls.push(`failed ${node}`),
    "Kernel.substitute": () => "AUTO",
    "Kernel.leave": (node: string) => {
      state.calls.push(`leave ${node}`);
      state.failing = [];
      return [{ group: "PROXY", from: "NODE", to: "AUTO" }];
    },
    "Kernel.answers": (node: string) => {
      state.calls.push(`ask ${node}`);
      return state.answers;
    },
    "Kernel.takeLost": () => state.lost.splice(0),
    "Kernel.comeBack": (switches: Switch[]) => {
      state.calls.push(`back ${switches.map((s) => s.from)}`);
      return switches.some((s) => state.groups.some((g) => g.name === s.group && g.now === s.to));
    },
    "Rules.hitsSince": () => Date.parse("2026-01-01T08:00:00"),
    "Rules.clearHits": () => {
      state.rules = state.rules.map((r) => ({ ...r, hits: 0, on: true }));
    },
    "RuleSets.add": (name: string, url: string) => {
      if (!name) throw new Error("请填写规则集名称，不能有空格");
      state.ruleSets = [...state.ruleSets, { name, url: url || "https://common.example", updated: 1, failures: 0 }];
    },
    "MenuBar.show": (running: boolean, up: string, down: string) =>
      void (state.menuBar = `${running ? "on" : "off"} ${up} ${down}`.trim()),
    "RuleSets.addOwn": (name: string, text: string) => {
      if (!text) throw new Error("请至少填写一行");
      state.ruleSets = [...state.ruleSets, { name, url: null, text, failures: 0 }];
    },
    "RuleSets.edit": (name: string, text: string) => {
      if (text.includes("?")) throw new Error("第 2 行：无法识别「?」");
      state.ruleSets = state.ruleSets.map((s) => (s.name === name ? { ...s, text } : s));
    },
    "RuleSets.remove": (name: string) => {
      if (name === "cn") throw new Error("还有 1 条规则在使用「cn」");
      state.ruleSets = state.ruleSets.filter((s) => s.name !== name);
    },
    "Traffic.summary": (days: number) => state.traffic(days),
    "Traffic.hosts": () => state.hosts,
    "Traffic.clear": () => {
      state.hosts = [];
      state.traffic = () => ({ upload: 0, download: 0, nodes: [], programs: [], days: [] });
    },
    "Settings.setAutoSwitch": (on: boolean) => {
      state.settings.autoSwitch = on;
    },
    "Webdav.get": () => state.webdav,
    "Webdav.set": (url: string, user: string, password: string, lock: string, hours?: number | null) => {
      if (!lock && !state.webdav.url) throw new Error("请设置备份密码");
      state.webdav = { ...state.webdav, url, user, hours: hours ?? null };
    },
    "Webdav.forget": () => void (state.webdav = { ...state.webdav, url: "" }),
    "Webdav.backUp": () => {
      if (state.webdav.user === "wrong") {
        state.webdav = { ...state.webdav, error: "用户名或密码不对", failures: 1 };
        throw new Error("用户名或密码不对");
      }
      state.webdav = { ...state.webdav, done: Date.now(), error: null, failures: 0 };
    },
    "Webdav.backUpIfDue": () => false,
    "Webdav.copies": () => [
      { name: "a", time: Date.parse("2026-01-02T03:04:00"), own: true },
      { name: "b", time: Date.parse("2026-01-01T03:04:00"), own: false },
    ],
    "Webdav.restore": (name: string) => void state.calls.push(`restore ${name}`),
    "Backups.list": () => state.backups,
    "Backups.restore": (time: number) => void state.calls.push(`restore ${time}`),
    "Backups.isLocked": () => state.lockedBy !== "",
    "Backups.importFrom": (path: string, password: string) => {
      if (!state.lockedBy) throw new Error("这不是云帆的备份文件");
      if (password !== state.lockedBy) throw new Error("密码不对，或文件已损坏");
      state.calls.push(`import ${path}`);
    },
    "Backups.exportTo": (path: string, password: string) =>
      void state.calls.push(`export ${path}${password ? ` with ${password}` : ""}`),
    "Codes.read": () => read(),
    "Codes.readFile": (path: string) => {
      state.calls.push(`read ${path}`);
      return read();
    },
    "Codes.asked": (link: string) => {
      const url = new URL(link).searchParams.get("url");
      if (!url) throw new Error("网页打开的链接里没有订阅网址");
      return { url, name: new URL(link).searchParams.get("name") ?? "", links: "" };
    },
    "Codes.ofNode": (name: string) => {
      if (name !== "A / HK") throw new Error("这个节点的设置写不成分享链接");
      return { image: NO_PICTURE, link: "trojan://p@a.example:443#HK" };
    },
    "Codes.ofSubscription": () => ({ image: NO_PICTURE, link: "https://a.example/sub" }),
    "Kernel.close": (id) => void state.calls.push(`close ${id ?? "all"}`),
    "Rules.list": () => state.rules,
    "Rules.targets": () => ["DIRECT", "PROXY", "REJECT"],
    "Rules.groups": () => state.ruleGroups,
    "Rules.add": (condition: Condition, target: string, note: string, group: string) => {
      const { value } = condition;
      if (value.includes(" ")) throw new Error("配置无效");
      state.rules = [
        { key: "new", label: "进程", value, target, note, group, hits: 0, on: true, simple: condition },
        ...state.rules,
      ];
    },
    "Rules.addMany": (kind: string, values: string[], set: string, target: string, note: string, group: string) => {
      state.calls.push(`many ${kind} ${values} ${set}`.trim());
      const rule = (value: string) => ({ key: value, label: "域名", value, target, note, group, hits: 0, on: true });
      state.rules = [...(set ? [set] : values).map(rule), ...state.rules];
    },
    "RuleSets.setUrl": (name: string, url: string) => {
      if (!url.startsWith("https://")) throw new Error("网址应以 http:// 或 https:// 开头");
      state.ruleSets = state.ruleSets.map((s) => (s.name === name ? { ...s, url } : s));
    },
    "Rules.addForSets": (sets: SetSource[], target: string, note: string, group: string) => {
      state.calls.push(`sets ${sets.map((s) => s.name)}`);
      const rules = sets.map((s) => ({
        key: s.name,
        label: "规则集",
        value: s.name,
        target,
        note,
        group,
        hits: 0,
        on: true,
      }));
      state.rules = [...rules, ...state.rules];
    },
    "Rules.addFor": (condition: Condition, target: string, note: string, minutes: number) => {
      const until = Date.now() + minutes * 60_000;
      state.rules = [
        {
          key: "passing",
          label: "域名",
          value: condition.value,
          target,
          note,
          group: "临时规则",
          hits: 0,
          on: true,
          until,
        },
        ...state.rules,
      ];
    },
    "Rules.setOn": (key: string, on: boolean) => {
      state.rules = state.rules.map((r) => (r.key === key ? { ...r, on } : r));
    },
    "Rules.keep": (key: string) => {
      state.rules = state.rules.map((r) => (r.key === key ? { ...r, until: null, group: "" } : r));
    },
    "Rules.edit": (key: string, condition: Condition | null, note: string) => {
      const at = state.rules.findIndex((r) => r.key === key);
      const value = condition?.value ?? state.rules[at]!.value;
      // The rule is in its key.
      const edited = { ...state.rules[at]!, key: `${at}:{"${value}","${note}"}`, value, note };
      state.rules = state.rules.with(at, edited);
      return edited.key;
    },
    "Rules.assign": (key: string, group: string) => {
      state.calls.push(`assign ${key} ${group}`);
      return key;
    },
    "Rules.editGroup": (name: string, newName: string, detail: string) => {
      state.rules = state.rules.map((r) => (r.group === name ? { ...r, group: newName } : r));
      state.ruleGroups = state.ruleGroups.map((g) => (g.name === name ? { ...g, name: newName, detail } : g));
    },
    "Rules.setGroupOn": (name: string, on: boolean) => {
      state.ruleGroups = state.ruleGroups.map((g) => (g.name === name ? { ...g, on } : g));
    },
    "Rules.moveGroup": (key: string, to: number) => {
      state.calls.push(`group of ${key} to ${to}`);
      // Rules in a row in one group, or in none, go together, as in the core.
      const runs: Rule[][] = [];
      for (const rule of state.rules.filter((r) => r.key !== "final")) {
        if (runs.at(-1)?.[0]?.group === rule.group) runs.at(-1)!.push(rule);
        else runs.push([rule]);
      }
      const at = runs.findIndex((run) => run.some((r) => r.key === key));
      runs.splice(to, 0, ...runs.splice(at, 1));
      state.rules = [...runs.flat(), ...state.rules.filter((r) => r.key === "final")];
      const names = [...new Set(runs.map((run) => run[0]!.group))];
      state.ruleGroups = names.flatMap((n) => state.ruleGroups.filter((g) => g.name === n));
    },
    "Rules.moveBefore": (key, before) => void state.calls.push(`move ${key} ${before}`),
    "Rules.remove": (key: string) => {
      state.rules = state.rules.filter((r) => r.key !== key);
      return key;
    },
    "Rules.setTarget": (key: string, target: string) => {
      state.rules = state.rules.map((r) => (r.key === key ? { ...r, target } : r));
    },
    "Rules.putBack": (removed: string) => void state.calls.push(`put back ${removed}`),
    "Rules.lookup": (text: string) => {
      if (!text) throw new Error("请填写网址、域名或 IP");
      return { condition: "规则集 cn", path: ["DIRECT"] };
    },
    "Settings.get": () => ({ ...state.settings }),
    "Tailscale.state": () =>
      state.settings.tailscale ? state.tailnet : { state: "off", login: "", network: "", entered: "" },
    "Tailscale.setOn": (on: boolean) => {
      state.settings.tailscale = on;
    },
    "Tailscale.setRoutes": (on: boolean) => {
      state.settings.tailscaleRoutes = on;
    },
    "Tailscale.devices": () => state.tailnetDevices,
    "Tailscale.device": (name: string) => state.tailnetDevices.find((d) => d.name === name) ?? null,
    "Tailscale.ping": (name: string) => {
      state.calls.push(`ping ${name}`);
      return state.tailnetLinks[name.split(".")[0]!] ?? null;
    },
    "Tailscale.asked": () => state.askedPorts,
    "Tailscale.arrived": () => state.arrived.splice(0),
    "Tailscale.received": () => state.received.splice(0),
    "Tailscale.showFiles": () => void state.calls.push("show files"),
    "Tailscale.setTarget": (name: string, target: string) => {
      state.tailnetDevices = state.tailnetDevices.map((d) => (d.name === name ? { ...d, target } : d));
    },
    "Tailscale.usedPorts": (ports: number[]) => ports.filter((port) => [5900, 6767].includes(port)),
    "Tailscale.setAwake": (on: boolean) => {
      state.settings.tailscaleAwake = on;
    },
    "Tailscale.own": () => state.tailnetDevices.find((d) => d.own) ?? null,
    "Tailscale.allowPort": (port: number, from: string) => {
      const { tailscaleOnly: only, tailscalePorts: ports } = state.settings;
      const device = { title: state.askedPorts.find((a) => a.from === from)!.device, address: from };
      const before = only.find((p) => p.port === port)?.devices ?? [];
      state.settings.tailscalePorts = [...new Set([...ports, port])];
      state.settings.tailscaleOnly = [...only.filter((p) => p.port !== port), { port, devices: [...before, device] }];
      state.askedPorts = state.askedPorts.filter((a) => a.port !== port || a.from !== from);
    },
    "Tailscale.setPortDevices": (port: number, addresses?: string[] | null) => {
      const titleOf = (address: string) => state.tailnetDevices.find((d) => d.addresses.includes(address))!.title;
      const devices = addresses?.map((address) => ({ title: titleOf(address), address }));
      const others = state.settings.tailscaleOnly.filter((p) => p.port !== port);
      state.settings.tailscaleOnly = devices ? [...others, { port, devices }] : others;
    },
    "Tailscale.setRelay": (target: string) => {
      state.settings.tailscaleRelay = target;
    },
    "Tailscale.hasIpv6": () => state.hasIpv6,
    "Tailscale.setDirectPort": (text: string) => {
      if (text && !(Number(text) >= 1024)) throw new Error(`请填写一个 1024 到 65535 之间的端口：${text}`);
      state.settings.tailscaleDirectPort = text ? Number(text) : null;
    },
    "Tailscale.networks": () => ["192.168.1.0/24"],
    "Tailscale.setNetworks": (text: string) => {
      if (text && !text.includes("/")) throw new Error(`请填写内网网段，例如 192.168.1.0/24：${text}`);
      state.settings.tailscaleNetworks = text.split(",").filter(Boolean);
    },
    "Tailscale.setExit": (on: boolean) => {
      state.settings.tailscaleExit = on;
    },
    "Tailscale.ignorePort": (port: number) => {
      state.calls.push(`ignore ${port}`);
      state.askedPorts = state.askedPorts.filter((a) => a.port !== port);
    },
    "Tailscale.setPorts": (text: string) => {
      if (text.includes("7890")) throw new Error("不能开放云帆自己的端口：7890");
      const ports = text.split(",").filter(Boolean).map(Number);
      state.settings.tailscalePorts = ports;
      state.settings.tailscaleOnly = state.settings.tailscaleOnly.filter((p) => ports.includes(p.port));
    },
    "Tailscale.setServer": (address: string) => {
      if (address && !address.includes("://")) throw new Error("请填写 https:// 开头的网址");
      if (state.settings.tailscaleServer !== address) leaveTailnet();
      state.settings.tailscaleServer = address;
    },
    "Tailscale.logOut": () => {
      state.calls.push("log out");
      leaveTailnet();
      state.settings.tailscale = false;
    },
    "Settings.setTun": (on: boolean) => {
      state.settings.tun = on;
    },
    "Settings.setSystemProxy": (on: boolean) => {
      state.settings.systemProxy = on;
    },
    "Settings.setBypass": (hosts: string[]) => {
      state.settings.bypass = hosts;
    },
    "Settings.fonts": () => ["Menlo", "Songti SC"],
    "Settings.setFont": (family: string) => {
      state.settings.font = family;
    },
    "Settings.setLanguage": (language: string) => {
      state.settings.language = language;
    },
    "Settings.setAppearance": (appearance: string) => {
      state.settings.appearance = appearance;
    },
    "Settings.setPort": (port: number) => {
      if (port < 1024) throw new Error("端口应在 1024 到 65535 之间");
      state.settings.port = port;
    },
    "Settings.setRuleSetMinutes": (minutes) => {
      if (state.denied) throw new Error("磁盘已满");
      state.settings.ruleSetMinutes = minutes;
    },
    "Settings.delayTest": () => state.delayTest,
    "Settings.setDelayTest": (test: DelayTest) => {
      state.delayTest = test;
    },
    "RuleSets.list": () => state.ruleSets,
    "RuleSets.updateDue": () => {
      state.calls.push("sets due");
      return false;
    },
    "RuleSets.update": (name) => {
      const done = (s: RuleSet) => ({ ...s, updated: Date.parse("2026-02-03T04:05:00"), error: null, failures: 0 });
      state.ruleSets = state.ruleSets.map((s) => (s.url && (!name || s.name === name) ? done(s) : s));
    },
    "Policies.list": () => state.policies,
    "Policies.save": (old: string | null, policy: Policy) => {
      if (!policy.name) throw new Error("请填写策略组名称");
      const rest = state.policies.filter((p) => p.name !== old);
      state.policies = [...rest, policy];
      const members = [{ name: "A / HK", speed: 2 << 20 }];
      state.groups = [
        ...state.groups.filter((g) => g.name !== old),
        {
          name: policy.name,
          selectable: policy.choice === "user",
          bySpeed: policy.choice === "speed",
          locked: false,
          takesNodes: policy.nodes != null,
          now: "A / HK",
          members,
        },
      ];
    },
    "Policies.addNodes": (names: string[]) => {
      state.calls.push(`nodes for ${names}`);
      const nodes = [{ name: "A / HK" }, { name: "A / JP" }];
      state.groups = state.groups.map((g) =>
        names.includes(g.name) ? { ...g, takesNodes: true, members: [...g.members, ...nodes] } : g,
      );
    },
    "Policies.remove": (name: string) => {
      if (name === "NODE") throw new Error("还有策略组「PROXY」在使用「NODE」");
      state.groups = state.groups.filter((g) => g.name !== name);
    },
    "Policies.preview": (filter: NodeFilter) => {
      if (filter.pattern.includes("(?i)(") || filter.countries.includes("JP")) return ["A / HK"];
      return ["A / HK", "A / JP"];
    },
    "Imports.look": (from: string) => {
      if (from.includes("bad")) throw new Error("这不是 Clash 或 Surge 的配置");
      state.calls.push(`look ${from}`);
      return state.found;
    },
    "Imports.lookInto": (id: string) => {
      state.calls.push(`look into ${id}`);
      return state.found;
    },
    "Imports.lookAtShipped": () => {
      state.calls.push("look at shipped");
      return state.found;
    },
    "Imports.add": (takesRest: boolean) => {
      state.calls.push(takesRest ? "import with the rest" : "import");
      return { ...state.found, rules: state.found.rules - 1 };
    },
    "Rules.removeGroup": (name: string) => {
      state.rules = state.rules.filter((r) => r.group !== name);
    },
    "Ports.list": () => state.ports,
    "Ports.targets": () => ["DIRECT", "PROXY", "NODE", "A / HK", "A / JP"],
    "Ports.save": (old: number | null, port: Port, password: string) => {
      if (port.user && !password && !state.ports.some((p) => p.port === old && p.user)) throw new Error("请填写密码");
      if (!port.target) throw new Error("请选择线路");
      state.ports = [...state.ports.filter((p) => p.port !== old), port];
    },
    "Ports.showExtension": () => void state.calls.push("extension"),
    "Ports.remove": (port: number) => {
      state.ports = state.ports.filter((p) => p.port !== port);
    },
    "Settings.setShareLogin": (user: string, password: string) => {
      if (user && !password && !state.settings.shareUser) throw new Error("请填写密码");
      state.settings.shareUser = user;
    },
    "Networks.list": () => ({ current: state.router, networks: state.networks, group: "PROXY" }),
    "Networks.save": (network: Network) => {
      if (!network.mode && !network.target) throw new Error("请选择模式或线路");
      state.networks = [...state.networks.filter((n) => n.router !== network.router), network];
    },
    "Networks.remove": (router: string) => {
      state.networks = state.networks.filter((n) => n.router !== router);
    },
    "Devices.list": () => state.devices,
    "Gateway.state": () => ({ ...state.gateway, forwards: state.settings.forwarding }),
    "Gateway.setKeepAwake": (on: boolean) => {
      state.settings.keepAwake = on;
    },
    "Devices.save": (key: string, name: string, target: string) => {
      state.devices = state.devices.map((d) => (d.key === key ? { ...d, name, target } : d));
    },
    "Settings.setShare": (share: string) => {
      if (share === "gateway" && !state.settings.tun) throw new Error("作为网关需要先开启 TUN 模式");
      Object.assign(state.settings, { share, forwarding: share === "gateway" });
    },
    "Settings.setAgent": (access: string) => {
      state.settings.agent = access;
    },
    "Agent.listen": () => {},
    "Agent.done": () => state.done.splice(0),
    "Agent.proposal": () => state.proposal,
    "Agent.decide": (id: number, agrees: boolean) => {
      if (state.denied) throw new Error("规则已经变化，请重新读取规则");
      state.calls.push(`${agrees ? "apply" : "decline"} ${id}`);
      state.proposal = null;
    },
    "Agent.undo": () => void state.calls.push("undo changes"),
    "Settings.setAgentUsage": (on: boolean) => {
      state.settings.agentUsage = on;
    },
    "Agent.install": () => "/home/me/.local/bin/yunfan",
    "Exits.list": () => state.exits,
    "Exits.check": () => {
      const known = {
        country: "JP",
        city: "Tokyo",
        refused: ["Claude"],
        unknown: [],
        at: Date.parse("2026-01-02T03:04:00"),
      };
      state.exits = [
        { node: "A / HK", ip: "203.0.113.7", works: ["ChatGPT", "Netflix"], ...known },
        { node: "A / JP", ip: "", works: [], ...known },
      ];
    },
    "Settings.syncDns": () => {},
    "Settings.asksRouter": () => state.asksRouter && state.settings.tun && !state.settings.publicDns,
    "Settings.setPublicDns": (on: boolean) => {
      state.settings.publicDns = on;
    },
    "Settings.setBlockIpv6": (on: boolean) => {
      state.settings.blockIpv6 = on;
    },
    "Settings.proxyTaken": () => state.proxyTaken,
    "Settings.syncProxy": () => void state.calls.push(state.settings.systemProxy ? "proxy" : "no proxy"),
    "Settings.options": () => state.options,
    "Settings.setOptions": (options: KernelOptions) => {
      if (!options.directDns) throw new Error("DNS 地址格式错误");
      state.options = options;
    },
    "Updates.installed": () => state.update.installed,
    "Updates.progress": () => null,
    "Updates.guardApp": (version: string) => void state.calls.push(`guard ${version}`),
    "Updates.appOpened": () => {
      if (state.calls.some((c) => c.startsWith("guard"))) state.calls.push("opened");
      const { wentBack } = state;
      state.wentBack = null;
      return wentBack;
    },
    "Updates.app": () => state.release,
    "Settings.revoke": () => {
      state.settings.authorized = false;
    },
    "Updates.check": () => state.update,
    "Updates.install": () => {
      state.update = { ...state.update, installed: state.update.latest, newer: false };
    },
    "Settings.setDelayConnects": (on: boolean) => {
      state.settings.delayConnects = on;
    },
    "Settings.setTraySpeed": (on: boolean) => {
      state.settings.traySpeed = on;
    },
    "Settings.setAutoStart": (on: boolean) => {
      state.settings.autoStart = on;
    },
    "Settings.authorize": () => {
      if (state.denied) throw new Error("已取消授权");
      state.settings.authorized = true;
    },
    "Subscriptions.list": () => state.subscriptions.map((s) => ({ ...s })),
    "Subscriptions.add": (name: string, url: string) => {
      if (!url.startsWith("https://")) throw new Error("订阅链接应以 http:// 或 https:// 开头");
      const added = { id: "2", name, host: "b.example", manual: false, enabled: true, nodes: [], rules: 0, groups: 0 };
      state.subscriptions.push({ ...added, broughtIn: false, notices: [], error: "连接超时", failures: 1 });
    },
    "Subscriptions.addManual": (name: string, links: string) => {
      if (!links.includes("://")) throw new Error("没有识别到节点");
      const nodes = links.split("\n").map((l) => node(l.split("#")[1]!, "trojan"));
      const own = { id: "3", name, host: "", manual: true, enabled: true, failures: 0, rules: 0, groups: 0 };
      state.subscriptions.push({ ...own, broughtIn: false, notices: [], nodes });
    },
    "Subscriptions.addNodes": (id: string, links: string) => {
      find(id).nodes.push(node(links.split("#")[1]!, "trojan"));
    },
    "Subscriptions.addChain": (name: string, entry: string, landing: string) => {
      state.calls.push(`chain ${name}: ${entry} > ${landing}`);
    },
    "Subscriptions.update": (id) => void state.calls.push(`update ${id}`),
    "Subscriptions.updateDue": () => false,
    "Subscriptions.setInterval": (id, minutes) => {
      find(id).interval = minutes;
    },
    "Subscriptions.updateAll": () => {
      state.calls.push("update all");
    },
    "Subscriptions.hideNodes": (id: string, keys: string[], hidden: boolean) => {
      state.calls.push(`${hidden ? "hide" : "show"} ${keys.join()}`);
      for (const n of find(id).nodes) if (keys.includes(n.key!)) n.hidden = hidden;
    },
    "Subscriptions.removeNode": (id: string, index: number, name: string) => {
      if (find(id).nodes[index]?.name !== name) throw new Error(`no node ${name} at ${index}`);
      find(id).nodes.splice(index, 1);
    },
    "Subscriptions.edit": (id, name, url) => {
      if (!name) throw new Error("请填写订阅名称");
      // Its name is in that of each node.
      const old = `${find(id).name} / `;
      const renamed = (member: string) => member.replace(old, `${name} / `);
      state.exits = state.exits.map((e) => ({ ...e, node: renamed(e.node) }));
      state.groups = state.groups.map((g) => ({
        ...g,
        now: renamed(g.now),
        members: g.members.map((m) => ({ ...m, name: renamed(m.name) })),
      }));
      Object.assign(find(id), { name }, url ? { host: new URL(url).host } : {});
    },
    "Subscriptions.remove": (id: string) => {
      state.subscriptions = state.subscriptions.filter((s) => s.id !== id);
    },
    "Subscriptions.setEnabled": (id: string, enabled: boolean) => {
      find(id).enabled = enabled;
    },
  };
  const desktop = {
    "Application.launchAtLogin": () => state.openAtLogin,
    "Application.setLaunchAtLogin": (on: boolean) => {
      state.openAtLogin = on;
    },
    "FileDialog.openFile": () => "/tmp/other.json",
    "FileDialog.saveFile": () => "/tmp/backup.json",
  };
  return {
    state,
    options: {
      platform: "macos",
      // Time moves as the tests move it, so none waits for a timer.
      clock: {},
      width: 960,
      height: 640,
      modules: { "app-native": native, "nsh/desktop": desktop },
    } as const,
  };
}
