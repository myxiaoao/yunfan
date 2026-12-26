// The live table of connections, and those that ended.
import { cleanup, resource, signal, View, windowSize, type Resource } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { Kernel, type Connection } from "app-native";
import { deviceAt, devices, loadDevices } from "./devices";
import { DevicesView } from "./DevicesView";
import { bytes, dateTime, duration, rate } from "./format";
import { linesOf } from "./groups";
import { DoneNotice } from "./DoneNotice";
import { siteOf } from "./domains";
import { clauses, counted, t } from "./i18n";
import { disconnect, disconnectAll, snapshot, status } from "./kernel";
import { showLog } from "./Logs";
import { PageBar } from "./PageBar";
import { addRule, rulesProblem, targetName, targets } from "./rules";
import { matches } from "./search";
import { settings } from "./settings";
import { TrafficView } from "./TrafficView";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { confirm, Dialog } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Label } from "./ui/label";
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
    width: 124,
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
/** The window's width that leaves the other columns what they need to be read. */
const ROOM_FOR_PORT = 1200;
const columns = () => (windowSize().width < ROOM_FOR_PORT ? COLUMNS : COLUMNS.toSpliced(2, 0, PORT));

const REFRESH_MS = 1000;

const search = signal("");
const sort = signal<DataTableSort | null>(null);
type Shown = "open" | "closed" | "traffic" | "devices";
const view = signal<Shown>("open");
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
];

const node = (c: Connection) => targetName(c.chain[0] ?? "");
/** The program, or for what comes from elsewhere the device. */
const maker = (c: Connection) => c.process || deviceAt(c.source);
/** The port at the program's end, by which other tools name the connection. */
const port = (c: Connection) => c.source.slice(c.source.lastIndexOf(":") + 1);
const opened = (c: Connection) => Date.parse(c.start);
const age = (c: Connection) => (c.end ?? Date.now()) - opened(c);

/** What a column sorts by: text, or a number that text would put in the wrong order. */
function sortValue(c: Connection, key: string): string | number {
  switch (key) {
    case "process":
      return maker(c).toLowerCase();
    case "port":
      return Number(port(c));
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
  // Few people let other devices in, and for the others the view would only be in the way.
  const hasDevices = () => settings().share !== "off" || !!devices()?.length || view() === "devices";
  const views = () => VIEWS.filter((v) => v.value !== "devices" || hasDevices());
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
    <If
      when={view() === "traffic"}
      else={
        <If when={view() === "devices"} else={<ConnectionTable />}>
          <DevicesView tabs={<ViewTabs />} />
        </If>
      }
    >
      <TrafficView tabs={<ViewTabs />} />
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
  void loadDevices();
  cleanup(() => clearInterval(timer));
  const clearClosed = () => {
    Kernel.clearClosed();
    closed.mutate([]);
  };
  const shown = () => {
    const all = showClosed() ? (closed() ?? []) : snapshot().connections;
    // A port only as a whole: a part of one, as 22, is in many of them.
    const isWanted = (c: Connection) =>
      port(c) === search().trim() || matches(`${c.host} ${maker(c)} ${node(c)} ${c.rule}`, search());
    return sorted(all.filter(isWanted));
  };
  const row = (c: Connection) => ({
    host: c.host,
    process: maker(c),
    port: port(c),
    // The subscription in front of it would take the room, and is among the details.
    node: linesOf(node(c)).title,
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
      <PageBar>
        <ViewTabs />
        <SearchField
          value={search()}
          placeholder={t("connections.search")}
          onChange={({ value }) => search.set(value)}
        />
        <Label kind="detail" class="px-1 tabular-nums">
          {counted("connection", shown().length)}
        </Label>
        <Dropdown testID="connections-more" accessibilityLabel={t("connections.more")} items={more()} />
      </PageBar>
      <Above when={rulesProblem() !== ""}>
        <Problem text={rulesProblem()} />
      </Above>
      <Table
        accessibilityLabel={showClosed() ? t("connections.closedTable") : t("connections.openTable")}
        empty={nothing()}
        onClear={search().trim() ? () => search.set("") : undefined}
        columns={columns()}
        data={shown().map(row)}
        sort={sort()}
        onSortChange={(next) => sort.set(next)}
        onRowPress={(e) => selected.set(shown()[e.row] ?? null)}
        onRowActivate={(e) => selected.set(shown()[e.row] ?? null)}
        onContextMenu={openMenu}
      />
      <DoneNotice />
      <Dialog
        open={selected() !== null}
        accessibilityLabel={t("connections.details")}
        onClose={() => selected.set(null)}
      >
        <If when={selected()}>{(c) => <Details of={c()} onClose={() => selected.set(null)} />}</If>
      </Dialog>
    </View>
  );
}

function Details(props: { of: Connection; onClose: () => void }) {
  // The connection as it was when it was pressed: the table goes on without it.
  const c = props.of;
  const facts: [string, string][] = [
    [t("connections.target"), c.host],
    ...(c.address ? [[t("connections.address"), c.address] as [string, string]] : []),
    [t("connections.source"), clauses([deviceAt(c.source), c.source])],
    [t("connections.protocol"), c.network.toUpperCase()],
    [t("connections.app"), c.processPath || t("connections.unknown")],
    [t("connections.rule"), c.rule],
    // The kernel lists the node first; people read the way the traffic goes.
    [t("connections.way"), [...c.chain].reverse().map(targetName).join(" → ")],
    [t("connections.started"), dateTime(opened(c))],
    [t("connections.age"), duration(age(c))],
    [t("connections.traffic"), t("connections.moved", { down: bytes(c.downloadTotal), up: bytes(c.uploadTotal) })],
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
            label={t("connections.end")}
            onPress={() => {
              void disconnect(c.id);
              props.onClose();
            }}
          />
        </If>
        <View class="flex-1" />
        <Button
          testID="connection-log"
          label={t("connections.log")}
          onPress={() => {
            props.onClose();
            void openLog(c);
          }}
        />
        <Button testID="close-details" label={t("common.close")} onPress={props.onClose} />
      </View>
    </>
  );
}

/** Shows all the kernel says about it. The address says at least why there is nothing. */
async function openLog(c: Connection) {
  showLog((await Kernel.logNumber(c.source).catch(() => null)) ?? c.source);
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

interface Subject {
  label: string;
  kind: string;
  value: string;
  /** The whole site, when the host is only a part of one. */
  site?: string;
}

/** What a rule can send elsewhere: where the connection goes, and the program that made it. */
function subjects(c: Connection): Subject[] {
  const host = c.host.slice(0, c.host.lastIndexOf(":"));
  const isAddress = host.includes(":") || /^[\d.]+$/.test(host);
  return [
    isAddress
      ? { label: t("connections.sendAddress"), kind: "ip_cidr", value: host }
      : { label: t("connections.sendSite"), kind: "domain_suffix", value: host, site: siteOf(host) },
    // With the helpers of the app, which often are what connects.
    ...(c.process ? [{ label: t("connections.sendApp"), kind: "process_name", value: c.app || c.process }] : []),
  ];
}

/** The time of a rule that is only to try something. */
const HOUR = 60;

function sendTo(subject: Subject, onDone?: () => void): MenuItem[] {
  const ways = (value: string, minutes?: number) =>
    targets().map((t) => ({
      label: targetName(t),
      onSelect: () => {
        void addRule({ condition: { kind: subject.kind, value }, target: t, minutes });
        onDone?.();
      },
    }));
  return [
    ...ways(subject.value),
    { type: "separator" },
    { label: t("connections.oneHour"), submenu: ways(subject.value, HOUR) },
    ...(subject.site
      ? [{ label: t("connections.sendWholeSite", { site: subject.site }), submenu: ways(subject.site) }]
      : []),
  ];
}

function menu(c: Connection): MenuItem[] {
  return [
    ...subjects(c).map((s) => ({ label: s.label, submenu: sendTo(s) })),
    { type: "separator" },
    { label: t("connections.log"), onSelect: () => void openLog(c) },
    { label: t("connections.endOne"), disabled: c.end != null, onSelect: () => void disconnect(c.id) },
  ];
}
