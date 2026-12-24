// The live table of connections, and those that ended.
import { cleanup, resource, signal, View, type Resource } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { Kernel, type Connection } from "app-native";
import { bytes, dateTime, duration, rate } from "./format";
import { DoneNotice } from "./DoneNotice";
import { disconnect, snapshot, status } from "./kernel";
import { addRule, rulesProblem, targetName, targets } from "./rules";
import { TrafficView } from "./TrafficView";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { confirm, Dialog } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { Table, type DataTableColumn, type DataTableContextMenu, type DataTableSort } from "./ui/table";

const COLUMNS: DataTableColumn[] = [
  { key: "host", title: "目标", width: 170, grow: 1, sortable: true },
  { key: "process", title: "进程", width: 100, grow: 1, sortable: true },
  { key: "node", title: "节点", width: 110, grow: 1, sortable: true },
  { key: "rule", title: "规则", width: 100, grow: 1, sortable: true },
  { key: "download", title: "下载", width: 96, align: "end", sortable: true },
  { key: "upload", title: "上传", width: 96, align: "end", sortable: true },
  { key: "start", title: "时长", width: 84, align: "end", sortable: true },
];

const REFRESH_MS = 1000;

const search = signal("");
const sort = signal<DataTableSort | null>(null);
type Shown = "open" | "closed" | "traffic";
const view = signal<Shown>("open");
const showClosed = () => view() === "closed";

const VIEWS: { value: Shown; label: string; testID: string }[] = [
  { value: "open", label: "活动", testID: "show-open" },
  { value: "closed", label: "已关闭", testID: "show-closed" },
  { value: "traffic", label: "流量", testID: "show-traffic" },
];

const node = (c: Connection) => targetName(c.chain[0] ?? "");
const opened = (c: Connection) => Date.parse(c.start);
const age = (c: Connection) => (c.end ?? Date.now()) - opened(c);

/** What a column sorts by: text, or a number that text would put in the wrong order. */
function sortValue(c: Connection, key: string): string | number {
  switch (key) {
    case "process":
      return c.process.toLowerCase();
    case "node":
      return node(c);
    case "rule":
      return c.rule;
    case "download":
      return showClosed() ? c.downloadTotal : c.download;
    case "upload":
      return showClosed() ? c.uploadTotal : c.upload;
    case "start":
      return age(c);
    default:
      return c.host;
  }
}

function sorted(connections: Connection[]): Connection[] {
  const by = sort();
  if (!by) return connections;
  const order = by.direction === "descending" ? -1 : 1;
  const keyed = connections.map((c) => ({ c, value: sortValue(c, by.key) }));
  keyed.sort((a, b) => (a.value < b.value ? -order : a.value > b.value ? order : 0));
  return keyed.map((k) => k.c);
}

function ViewTabs() {
  return <Tabs accessibilityLabel="连接页内容" of={VIEWS} value={view()} onChange={({ value }) => view.set(value)} />;
}

export function Connections() {
  return (
    <If when={view() === "traffic"} else={<ConnectionTable />}>
      <View class="flex-1 gap-2">
        <View class="flex-row px-4">
          <ViewTabs />
        </View>
        <TrafficView />
      </View>
    </If>
  );
}

function ConnectionTable() {
  const selected = signal<Connection | null>(null);
  /** Those that ended, newest first. */
  const closed: Resource<Connection[]> = resource(showClosed, async () => {
    const next = await Kernel.closed();
    const before = closed();
    // An equal list would still draw the table again.
    return before && next.length === before.length && next[0]?.id === before[0]?.id ? before : next;
  });
  const timer = setInterval(() => showClosed() && closed.refetch(), REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const clearClosed = () => {
    Kernel.clearClosed();
    closed.mutate([]);
  };
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    const all = showClosed() ? (closed() ?? []) : snapshot().connections;
    return sorted(all.filter((c) => `${c.host} ${c.process} ${node(c)} ${c.rule}`.toLowerCase().includes(wanted)));
  };
  const row = (c: Connection) => ({
    host: c.host,
    process: c.process,
    node: node(c),
    rule: c.rule,
    // An ended connection has no speed: what it moved in all says more.
    download: showClosed() ? bytes(c.downloadTotal) : rate(c.download),
    upload: showClosed() ? bytes(c.uploadTotal) : rate(c.upload),
    start: duration(age(c)),
  });
  const nothing = () => {
    if (search().trim()) return `没有符合「${search().trim()}」的连接`;
    if (showClosed()) return closed() ? "还没有已关闭的连接" : "";
    return status().kind === "running" ? "现在没有连接" : "启动内核后可以查看连接";
  };
  const more = (): MenuItem[] =>
    showClosed()
      ? [{ label: "清空已关闭的连接", disabled: !closed()?.length, onSelect: clearClosed }]
      : [
          {
            label: "断开全部连接…",
            destructive: true,
            disabled: !snapshot().connections.length,
            onSelect: () => void closeAll(),
          },
        ];
  const openMenu = (e: DataTableContextMenu) => {
    const connection = e.row == null ? undefined : shown()[e.row];
    if (connection) void Menu.popup(menu(connection), { x: e.x, y: e.y });
  };
  return (
    <View class="flex-1 gap-2">
      <View class="flex-row items-center gap-2 px-4">
        <ViewTabs />
        <SearchField
          value={search()}
          placeholder="搜索目标、进程、节点或规则"
          onChange={({ value }) => search.set(value)}
        />
        <Label kind="detail" class="w-76 text-end tabular-nums">
          {`${shown().length} 个连接 · 下载 ${bytes(snapshot().download)} · 上传 ${bytes(snapshot().upload)}`}
        </Label>
        <Dropdown testID="connections-more" accessibilityLabel="连接页的更多操作" items={more()} />
      </View>
      <View class="px-4">
        <Problem text={rulesProblem()} />
      </View>
      <Table
        accessibilityLabel={showClosed() ? "已关闭的连接" : "活动的连接"}
        empty={nothing()}
        columns={COLUMNS}
        data={shown().map(row)}
        sort={sort()}
        onSortChange={(next) => sort.set(next)}
        onRowPress={(e) => selected.set(shown()[e.row] ?? null)}
        onRowActivate={(e) => selected.set(shown()[e.row] ?? null)}
        onContextMenu={openMenu}
      />
      <DoneNotice />
      <Dialog open={selected() !== null} accessibilityLabel="连接详情" onClose={() => selected.set(null)}>
        <If when={selected()}>{(c) => <Details of={c()} onClose={() => selected.set(null)} />}</If>
      </Dialog>
    </View>
  );
}

function Details(props: { of: Connection; onClose: () => void }) {
  // The connection as it was when it was pressed: the table goes on without it.
  const c = props.of;
  const facts: [string, string][] = [
    ["目标", c.host],
    ...(c.address ? [["目标 IP", c.address] as [string, string]] : []),
    ["来源", c.source],
    ["协议", c.network.toUpperCase()],
    ["进程", c.processPath || "未知"],
    ["规则", c.rule],
    // The kernel lists the node first; people read the way the traffic goes.
    ["线路", [...c.chain].reverse().map(targetName).join(" → ")],
    ["建立时间", dateTime(opened(c))],
    ["时长", duration(age(c))],
    ["流量", `下载 ${bytes(c.downloadTotal)} · 上传 ${bytes(c.uploadTotal)}`],
  ];
  return (
    <>
      <View class="gap-2">
        <Each of={facts}>
          {(fact) => (
            <View class="flex-row gap-3">
              <Label kind="detail" class="w-20">
                {fact()[0]}
              </Label>
              <Label class="flex-1 select-text">{fact()[1]}</Label>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row items-center gap-2">
        <Each of={subjects(c)} key="index">
          {(subject) => (
            <Dropdown label={subject().label} disabled={!targets().length} items={sendTo(subject(), props.onClose)} />
          )}
        </Each>
        <If when={c.end == null}>
          <Button
            testID="end-connection"
            variant="danger"
            label="断开"
            onPress={() => {
              void disconnect(c.id);
              props.onClose();
            }}
          />
        </If>
        <View class="flex-1" />
        <Button testID="close-details" label="关闭" onPress={props.onClose} />
      </View>
    </>
  );
}

async function closeAll() {
  const count = snapshot().connections.length;
  const goOn = await confirm({
    title: `断开全部 ${count} 个连接？`,
    description: "正在进行的下载和远程登录会中断。多数软件会自动重新连接。",
    action: "全部断开",
  });
  if (goOn) await disconnect();
}

interface Subject {
  label: string;
  kind: string;
  value: string;
}

/** What a rule can send elsewhere: where the connection goes, and the program that made it. */
function subjects(c: Connection): Subject[] {
  const host = c.host.slice(0, c.host.lastIndexOf(":"));
  const isAddress = host.includes(":") || /^[\d.]+$/.test(host);
  return [
    { label: isAddress ? "这个 IP 改走" : "这个网站改走", kind: isAddress ? "ip_cidr" : "domain_suffix", value: host },
    ...(c.process ? [{ label: "这个软件改走", kind: "process_name" as const, value: c.process }] : []),
  ];
}

function sendTo(subject: Subject, onDone?: () => void): MenuItem[] {
  return targets().map((t) => ({
    label: targetName(t),
    onSelect: () => {
      void addRule({ condition: { kind: subject.kind, value: subject.value }, target: t });
      onDone?.();
    },
  }));
}

function menu(c: Connection): MenuItem[] {
  return [
    ...subjects(c).map((s) => ({ label: s.label, submenu: sendTo(s) })),
    { type: "separator" },
    { label: "断开连接", disabled: c.end != null, onSelect: () => void disconnect(c.id) },
  ];
}
