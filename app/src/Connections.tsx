// The live table of connections, and those that ended.
import { Clipboard, resource, signal, View, windowSize, type Resource } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { Kernel, type Connection } from "app-native";
import {
  age,
  ConnectionDetails,
  hostOf,
  maker,
  node,
  openLog,
  port,
  sendTo,
  subjects,
  wayOf,
} from "./ConnectionDetails";
import { search, view, type Shown } from "./connection-view";
import { devices, loadDevices } from "./devices";
import { DevicesView } from "./DevicesView";
import { bytes, duration, rate } from "./format";
import { kindOfWay, linesOf } from "./groups";
import { DoneNotice } from "./DoneNotice";
import { clauses, counted, t } from "./i18n";
import { disconnect, disconnectAll, snapshot, status } from "./kernel";
import { PageBar } from "./PageBar";
import { rulesProblem } from "./rules";
import { inField, matchesFields } from "./search";
import { keepLooking } from "./seen";
import { settings } from "./settings";
import { loadTailnetDevices } from "./tailnet";
import { TailnetView } from "./TailnetView";
import { TrafficView } from "./TrafficView";
import { IconButton } from "./ui/button";
import { Tabs } from "./ui/choice";
import { confirm, Dialog } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Above, Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { Table, type DataTableColumn, type DataTableContextMenu, type DataTableSort } from "./ui/table";

/** Together no wider than the smallest window has room for, or the last one is cut. */
const COLUMNS: DataTableColumn[] = [
  {
    key: "host",
    get title() {
      return t("connections.target");
    },
    width: 116,
    grow: 1,
    sortable: true,
  },
  {
    key: "process",
    get title() {
      return t("connections.program");
    },
    width: 84,
    grow: 1,
    sortable: true,
  },
  {
    key: "node",
    get title() {
      return t("connections.node");
    },
    width: 96,
    grow: 1,
    sortable: true,
  },
  {
    key: "rule",
    get title() {
      return t("connections.rule");
    },
    width: 84,
    grow: 1,
    sortable: true,
  },
  {
    key: "download",
    get title() {
      return t("connections.download");
    },
    width: 104,
    align: "end",
    sortable: true,
  },
  {
    key: "upload",
    get title() {
      return t("connections.upload");
    },
    width: 104,
    align: "end",
    sortable: true,
  },
  {
    key: "start",
    get title() {
      return t("connections.age");
    },
    width: 76,
    align: "end",
    sortable: true,
  },
];

/** Beside the program, where the window has room for it: among the details it always is. */
const PORT: DataTableColumn = {
  key: "port",
  get title() {
    return t("connections.port");
  },
  width: 96,
  sortable: true,
};
const NETWORK: DataTableColumn = {
  key: "network",
  get title() {
    return t("connections.protocol");
  },
  width: 72,
  sortable: true,
};
/** What an open one moved in all; for those that ended the other two say it. */
const MOVED: DataTableColumn = {
  key: "moved",
  get title() {
    return t("connections.movedInAll");
  },
  width: 104,
  align: "end",
  sortable: true,
};
const END: DataTableColumn = { key: "end", title: "", width: 48, sortable: false, resizable: false };
/** What the mark before a node takes, which the program gives where there is little room. */
const MARK = 20;
/** The widths of the window that leave the other columns what they need to be read. */
const ROOM_FOR = { rule: 1000, end: 1000, port: 1200, all: 1400 };
function columns(): DataTableColumn[] {
  const { width } = windowSize();
  const [host, process, node, rule, download, upload, start] = COLUMNS as [DataTableColumn, ...DataTableColumn[]];
  const hasAll = width >= ROOM_FOR.all;
  const hasRule = width >= ROOM_FOR.rule;
  return [
    // Where the rule has no room, the site and the program share its place: the details have the rule.
    hasRule ? { ...host, grow: 2 } : { ...host, width: host.width! + rule!.width! / 2 },
    ...(hasAll ? [NETWORK] : []),
    hasRule ? process : { ...process!, width: process!.width! + rule!.width! / 2 - MARK },
    ...(width >= ROOM_FOR.port ? [PORT] : []),
    // Before the node its group, which has to have room.
    width >= ROOM_FOR.port
      ? { ...node!, title: t("connections.groupAndNode"), width: 160 }
      : hasRule
        ? node
        : { ...node!, width: node!.width! + MARK },
    ...(hasRule ? [rule] : []),
    download,
    upload,
    ...(hasAll && !showClosed() ? [MOVED] : []),
    start,
    ...(width >= ROOM_FOR.end && !showClosed() ? [END] : []),
  ].filter((c) => c !== undefined);
}

const REFRESH_MS = 1000;
/** What a cell says by the way. */
const PORT_PART = /:\d+$/;
const GROUP_PART = /^.* · /;

const sort = signal<DataTableSort | null>(null);
/** The first of its chain is where it went out. */
const wayOfChain = (c?: Connection) => kindOfWay(c?.chain[0] ?? "");
const showClosed = () => view() === "closed";

const VIEWS: { value: Shown; label: string; testID: string }[] = [
  {
    value: "open",
    get label() {
      return t("connections.open");
    },
    testID: "show-open",
  },
  {
    value: "closed",
    get label() {
      return t("connections.closed");
    },
    testID: "show-closed",
  },
  {
    value: "traffic",
    get label() {
      return t("connections.traffic");
    },
    testID: "show-traffic",
  },
  {
    value: "devices",
    get label() {
      return t("connections.devices");
    },
    testID: "show-devices",
  },
  {
    value: "tailnet",
    get label() {
      return t("tailscale.title");
    },
    testID: "show-tailnet",
  },
];

/** What a column sorts by: text, or a number that text would put in the wrong order. */
function sortValue(c: Connection, key: string): string | number {
  switch (key) {
    case "process":
      return maker(c).toLowerCase();
    case "port":
      return Number(port(c));
    case "node":
      return wayOf(c);
    case "network":
      return c.network;
    case "moved":
      return c.downloadTotal + c.uploadTotal;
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
  // Few people let other devices in, and for the others the view would only be in the way.
  const hasDevices = () => settings().share !== "off" || !!devices()?.length || view() === "devices";
  const hasTailnet = () => settings().tailscale || view() === "tailnet";
  const isWanted: Partial<Record<Shown, () => boolean>> = { devices: hasDevices, tailnet: hasTailnet };
  const views = () => VIEWS.filter((v) => isWanted[v.value]?.() ?? true);
  return (
    <Tabs
      accessibilityLabel={t("connections.views")}
      of={views()}
      value={view()}
      onChange={({ value }) => view.set(value)}
    />
  );
}

export function Connections() {
  return (
    <>
      <If when={view() === "open" || view() === "closed"}>
        <ConnectionTable />
      </If>
      <If when={view() === "traffic"}>
        <TrafficView tabs={<ViewTabs />} />
      </If>
      <If when={view() === "devices"}>
        <DevicesView tabs={<ViewTabs />} />
      </If>
      <If when={view() === "tailnet"}>
        <TailnetView tabs={<ViewTabs />} />
      </If>
    </>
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
  keepLooking(() => showClosed() && closed.refetch(), REFRESH_MS);
  void loadDevices();
  // For the names of those that connect to this Mac.
  if (settings().tailscale) void loadTailnetDevices();
  const clearClosed = () => {
    Kernel.clearClosed();
    closed.mutate([]);
  };
  const shown = () => {
    const all = showClosed() ? (closed() ?? []) : snapshot().connections;
    // A port only as a whole: a part of one, as 22, is in many of them.
    const isWanted = (c: Connection) =>
      port(c) === search().trim() ||
      matchesFields({ host: c.host, app: maker(c), node: wayOf(c), rule: c.rule, net: c.network }, search());
    return kept(sorted(all.filter(isWanted)));
  };
  /** The order while the pointer is over the rows: they would move away under it. */
  const order = signal<Map<string, number> | null>(null);
  const kept = (rows: Connection[]) => {
    const places = order();
    // New ones go to the end.
    const placeOf = (c: Connection) => places?.get(c.id) ?? Infinity;
    return places ? [...rows].sort((a, b) => (placeOf(a) < placeOf(b) ? -1 : placeOf(a) > placeOf(b) ? 1 : 0)) : rows;
  };
  const hold = () => order() ?? order.set(new Map(shown().map((c, i) => [c.id, i])));
  const row = (c: Connection) => ({
    host: c.host,
    process: maker(c),
    port: port(c),
    node: windowSize().width < ROOM_FOR.port ? linesOf(node(c)).title : wayOf(c),
    network: c.network.toUpperCase(),
    moved: bytes(c.downloadTotal + c.uploadTotal),
    end: "",
    rule: c.rule,
    // An ended connection has no speed: what it moved in all says more.
    download: showClosed() ? bytes(c.downloadTotal) : rate(c.download),
    upload: showClosed() ? bytes(c.uploadTotal) : rate(c.upload),
    start: duration(age(c)),
  });
  const nothing = () => {
    if (search().trim()) return t("connections.noMatch", { text: search().trim() });
    if (showClosed()) return closed() ? t("connections.noneClosed") : "";
    return status().kind === "running" ? t("connections.noneOpen") : t("connections.needsKernel");
  };
  const more = (): MenuItem[] =>
    showClosed()
      ? [{ label: t("connections.clearClosed"), disabled: !closed()?.length, onSelect: clearClosed }]
      : [
          {
            label: search().trim()
              ? t("connections.closeFound", { connections: counted("connection", shown().length) })
              : t("connections.closeAll"),
            destructive: true,
            disabled: !shown().length,
            onSelect: () => void close(search().trim() ? shown().map((c) => c.id) : null),
          },
        ];
  const openMenu = (e: DataTableContextMenu) => {
    const connection = e.row == null ? undefined : shown()[e.row];
    if (connection) void Menu.popup(menu(connection), { x: e.x, y: e.y });
  };
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.connections")}
        about={clauses([counted("connection", shown().length), order() && sort() ? t("connections.held") : ""])}
        below={
          <>
            <ViewTabs />
            <SearchField
              value={search()}
              placeholder={t("connections.search")}
              onChange={({ value }) => search.set(value)}
            />
          </>
        }
      >
        <Dropdown testID="connections-more" accessibilityLabel={t("connections.more")} items={more()} />
      </PageBar>
      <Above when={rulesProblem() !== ""}>
        <Problem text={rulesProblem()} />
      </Above>
      <View class="flex-1" onMouseEnter={hold} onMouseLeave={() => order.set(null)}>
        <Table
          accessibilityLabel={showClosed() ? t("connections.closedTable") : t("connections.openTable")}
          empty={nothing()}
          onClear={search().trim() ? () => search.set("") : undefined}
          columns={columns()}
          data={shown().map(row)}
          sort={sort()}
          onSortChange={(next) => {
            order.set(null);
            sort.set(next);
          }}
          onRowPress={(e) => selected.set(shown()[e.row] ?? null)}
          onRowActivate={(e) => selected.set(shown()[e.row] ?? null)}
          onContextMenu={openMenu}
          faint={{ host: PORT_PART, node: GROUP_PART }}
          marks={{ node: (row) => wayOfChain(shown()[row]) }}
          cells={{
            end: (row) => (
              <IconButton
                quiet
                small
                icon="x"
                label={t("connections.endOf", { host: shown()[row]?.host ?? "" })}
                onPress={() => {
                  const c = shown()[row];
                  if (c) void disconnect(c.id);
                }}
              />
            ),
          }}
        />
      </View>
      <DoneNotice />
      <Dialog
        open={selected() !== null}
        accessibilityLabel={t("connections.details")}
        onClose={() => selected.set(null)}
      >
        <If when={selected()}>{(c) => <ConnectionDetails of={c()} onClose={() => selected.set(null)} />}</If>
      </Dialog>
    </View>
  );
}

/** Closes these, or all without any. */
async function close(ids: string[] | null) {
  const goOn = await confirm({
    title: ids
      ? t("connections.askFound", { connections: counted("connection", ids.length) })
      : t("connections.askAll", { connections: counted("connection", snapshot().connections.length) }),
    description: t("connections.askDetail"),
    action: ids ? t("connections.end") : t("connections.endAll"),
  });
  if (goOn) await (ids ? disconnectAll(ids) : disconnect());
}

function menu(c: Connection): MenuItem[] {
  const only = (label: string, field: string, value: string) => ({
    label,
    disabled: !value,
    onSelect: () => search.set(inField(field, value)),
  });
  return [
    ...subjects(c).map((s) => ({ label: s.label, submenu: sendTo(s) })),
    { type: "separator" },
    {
      label: t("connections.only"),
      submenu: [
        only(maker(c), "app", maker(c)),
        only(linesOf(node(c)).title, "node", linesOf(node(c)).title),
        only(c.rule, "rule", c.rule),
      ].filter((item) => !item.disabled),
    },
    { label: t("connections.copyHost"), onSelect: () => void Clipboard.writeText(hostOf(c)) },
    { type: "separator" },
    { label: t("connections.log"), onSelect: () => void openLog(c) },
    { label: t("connections.endOne"), disabled: c.end != null, onSelect: () => void disconnect(c.id) },
  ];
}
