// The live table of connections, and those that ended.
import { signal, Text, View } from "nsh";
import { DataTable, Dialog, type DataTableColumn, type DataTableContextMenu, type DataTableSort } from "nsh/base";
import { Menu, type MenuItem } from "nsh/desktop";
import { Kernel, type Connection } from "app-native";
import { Action, Choice, Search } from "./controls";
import { bytes, dateTime, rate, since } from "./format";
import { closed, snapshot } from "./kernel";
import { addRule, openRules, rulesProblem, targetName, targets, type Kind } from "./rules";

const COLUMNS: DataTableColumn[] = [
  { key: "host", title: "目标", width: 200, grow: 1, sortable: true },
  { key: "process", title: "进程", width: 120, grow: 1, sortable: true },
  { key: "node", title: "节点", width: 140, grow: 1, sortable: true },
  { key: "rule", title: "规则", width: 120, grow: 1, sortable: true },
  { key: "download", title: "下载", width: 110, align: "end", sortable: true },
  { key: "upload", title: "上传", width: 110, align: "end", sortable: true },
  { key: "start", title: "时长", width: 90, align: "end", sortable: true },
];

const search = signal("");
const sort = signal<DataTableSort | null>(null);
const showClosed = signal(false);

const node = (c: Connection) => c.chain[0] ?? "";
const opened = (c: Connection) => Date.parse(c.start);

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
      return -opened(c);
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

export function Connections() {
  openRules();
  const selected = signal<Connection | null>(null);
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    const all = showClosed() ? closed() : snapshot().connections;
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
    start: since(opened(c)),
  });
  const openMenu = (e: DataTableContextMenu) => {
    const connection = e.row == null ? undefined : shown()[e.row];
    if (connection) void Menu.popup(menu(connection), { x: e.x, y: e.y });
  };
  return (
    <View class="flex-1 gap-2">
      <View class="flex-row items-center gap-2 px-4">
        <Choice testID="show-open" label="活动" chosen={!showClosed()} onPress={() => showClosed.set(false)} />
        <Choice testID="show-closed" label={`已关闭 ${closed().length}`} chosen={showClosed()} onPress={() => showClosed.set(true)} />
        <Search value={search()} placeholder="搜索目标、进程、节点或规则" onChange={(v) => search.set(v)} />
        <Text class="text-sm text-muted-foreground">
          {`${shown().length} 个连接 · 下载 ${bytes(snapshot().download)} · 上传 ${bytes(snapshot().upload)}`}
        </Text>
        <If when={!showClosed()}>
          <Action testID="close-all" label="全部断开" onPress={() => close()} />
        </If>
        <If when={showClosed()}>
          <Action label="清空" onPress={() => closed.set([])} />
        </If>
      </View>
      <If when={rulesProblem() !== ""}>
        <Text class="px-4 text-sm text-destructive">{rulesProblem()}</Text>
      </If>
      <DataTable
        class="flex-1"
        columns={COLUMNS}
        data={shown().map(row)}
        sort={sort()}
        onSortChange={(e) => sort.set(e.sort)}
        onRowPress={(e) => selected.set(shown()[e.row] ?? null)}
        onContextMenu={openMenu}
        classes={{
          headerCell: "px-4 text-xs text-muted-foreground",
          cell: "px-4 text-sm text-foreground",
          rowHover: "bg-muted",
          sortAscending: "text-muted-foreground opacity-40 selected:text-foreground selected:opacity-100",
          sortDescending: "text-muted-foreground opacity-40 selected:text-foreground selected:opacity-100",
        }}
      />
      <Dialog
        open={selected() !== null}
        onOpenChange={(e) => !e.open && selected.set(null)}
        backdropClass="bg-black/40"
        class="m-auto max-h-full w-[560px] shrink gap-2 rounded-xl border border-border bg-background p-5"
      >
        <If when={selected() !== null}>
          <Details of={selected()!} onClose={() => selected.set(null)} />
        </If>
      </Dialog>
    </View>
  );
}

function Details(props: { of: Connection; onClose: () => void }) {
  const c = props.of;
  const facts: [string, string][] = [
    ["目标", c.host],
    ...(c.address ? [["目标 IP", c.address] as [string, string]] : []),
    ["来源", c.source],
    ["协议", c.network.toUpperCase()],
    ["进程", c.processPath || "未知"],
    ["规则", c.rule],
    // The kernel lists the node first; people read the way the traffic goes.
    ["线路", [...c.chain].reverse().join(" → ")],
    ["建立时间", dateTime(opened(c))],
    ["流量", `下载 ${bytes(c.downloadTotal)} · 上传 ${bytes(c.uploadTotal)}`],
  ];
  return (
    <View class="gap-2">
      <Each of={facts}>
        {(fact) => (
          <View class="flex-row gap-3">
            <Text class="w-20 text-sm text-muted-foreground">{fact()[0]}</Text>
            <Text class="flex-1 text-sm text-foreground select-text">{fact()[1]}</Text>
          </View>
        )}
      </Each>
      <View class="flex-row justify-end pt-2">
        <Action testID="close-details" label="关闭" onPress={props.onClose} />
      </View>
    </View>
  );
}

const close = (id?: string) => void Kernel.close(id ?? null).catch(() => {});

function menu(c: Connection): MenuItem[] {
  const host = c.host.slice(0, c.host.lastIndexOf(":"));
  const isAddress = host.includes(":") || /^[\d.]+$/.test(host);
  const send = (kind: Kind, value: string): MenuItem => ({
    label: `${value} 改走`,
    submenu: targets().map((t) => ({ label: targetName(t), onSelect: () => void addRule(kind, value, t) })),
  });
  return [
    send(isAddress ? "ip_cidr" : "domain_suffix", host),
    ...(c.process ? [send("process_name", c.process)] : []),
    { type: "separator" },
    { label: "断开连接", disabled: showClosed(), onSelect: () => close(c.id) },
  ];
}
