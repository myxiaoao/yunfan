// The live table of connections.
import { signal, Text, View } from "nsh";
import { DataTable, type DataTableColumn, type DataTableContextMenu } from "nsh/base";
import { Menu, type MenuItem } from "nsh/desktop";
import { Kernel, type Connection } from "app-native";
import { Action, Search } from "./controls";
import { bytes, rate } from "./format";
import { snapshot } from "./kernel";
import { addRule, openRules, rulesProblem, targetName, targets, type Kind } from "./rules";

const COLUMNS: DataTableColumn[] = [
  { key: "host", title: "目标", width: 220, grow: 1 },
  { key: "process", title: "进程", width: 130, grow: 1 },
  { key: "node", title: "节点", width: 160, grow: 1 },
  { key: "rule", title: "规则", width: 140, grow: 1 },
  { key: "download", title: "下载", width: 120, align: "end" },
  { key: "upload", title: "上传", width: 120, align: "end" },
];

const search = signal("");

export function Connections() {
  openRules();
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return snapshot().connections.filter((c) => `${c.host} ${c.process} ${c.node} ${c.rule}`.toLowerCase().includes(wanted));
  };
  const openMenu = (e: DataTableContextMenu) => {
    const connection = e.row == null ? undefined : shown()[e.row];
    if (connection) void Menu.popup(menu(connection), { x: e.x, y: e.y });
  };
  return (
    <View class="flex-1 gap-2">
      <View class="flex-row items-center gap-3 px-4">
        <Search value={search()} placeholder="搜索目标、进程、节点或规则" onChange={(v) => search.set(v)} />
        <Text class="text-sm text-muted-foreground">
          {`${shown().length} 个连接 · 下载 ${bytes(snapshot().download)} · 上传 ${bytes(snapshot().upload)}`}
        </Text>
        <Action testID="close-all" label="全部断开" onPress={() => close()} />
      </View>
      <If when={rulesProblem() !== ""}>
        <Text class="px-4 text-sm text-destructive">{rulesProblem()}</Text>
      </If>
      <DataTable
        class="flex-1"
        columns={COLUMNS}
        data={shown().map((c) => ({ ...c, download: rate(c.download), upload: rate(c.upload) }))}
        onContextMenu={openMenu}
        classes={{
          headerCell: "px-4 text-xs text-muted-foreground",
          cell: "px-4 text-sm text-foreground",
          rowHover: "bg-muted",
        }}
      />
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
    { label: "断开连接", onSelect: () => close(c.id) },
  ];
}
