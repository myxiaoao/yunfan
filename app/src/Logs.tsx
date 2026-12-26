// The logs of the kernel and of the app, newest at the end. A search goes through all that is kept.
import { cleanup, Clipboard, resource, signal, View, type Resource } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { Kernel, type LogLine } from "app-native";
import { openPage } from "./navigation";
import { PageBar } from "./PageBar";
import { Button, IconButton } from "./ui/button";
import { Tabs } from "./ui/choice";
import { SearchField } from "./ui/field";
import { Label, type LabelLook } from "./ui/label";
import { Empty } from "./ui/layout";
import { List, popup } from "./ui/list";

const REFRESH_MS = 1000;
/** As many lines as are read at once. */
const LIMIT = 1000;

type Source = "recent" | "problems" | "app";

const SOURCES: { value: Source; label: string; testID: string }[] = [
  { value: "recent", label: "内核", testID: "log-all" },
  // Of the last week, where the others are of the last minutes.
  { value: "problems", label: "警告和错误", testID: "log-problems" },
  { value: "app", label: "云帆", testID: "log-app" },
];

const READ = { recent: Kernel.logs, problems: Kernel.problems, app: Kernel.journal };

const search = signal("");
const source = signal<Source>("recent");
const words = () => search().trim();
/** Whether the lines are those of one connection. */
const isFollowing = () => /^\d{5,}$/.test(words());

/** Shows the kernel's lines that have this text. */
export function showLog(text: string) {
  source.set("recent");
  search.set(text);
  openPage("logs");
}

export function Logs() {
  const paused = signal(false);
  const copied = signal(false);
  /** What the lines that are shown were read for. */
  let asked = "";
  const log: Resource<LogLine[]> = resource(
    () => ({ from: source(), text: words() }),
    async ({ from, text }) => {
      const next = await READ[from](text);
      const before = asked === `${from} ${text}` ? log() : undefined;
      asked = `${from} ${text}`;
      // An equal list would still draw the rows again.
      return before && mark(before) === mark(next) ? before : next;
    },
  );
  const timer = setInterval(() => !paused() && log.refetch(), REFRESH_MS);
  cleanup(() => clearInterval(timer));

  const shown = () => log() ?? [];
  const nothing = () => {
    if (!log()) return "";
    return words() ? `没有符合「${words()}」的日志` : "没有日志";
  };
  const count = () => (shown().length < LIMIT ? `${shown().length} 行` : `最近 ${LIMIT} 行`);
  /** The lines of the last minutes need no date. */
  const isToday = () => source() === "recent" && !words();
  const copy = async () => {
    await Clipboard.writeText(shown().map(asText).join("\n"));
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  return (
    <View class="flex-1">
      <PageBar>
        <Tabs
          accessibilityLabel="日志范围"
          of={SOURCES}
          value={source()}
          onChange={({ value }) => {
            source.set(value);
            paused.set(false);
          }}
        />
        <SearchField value={search()} placeholder="搜索 7 天内的日志" onChange={({ value }) => search.set(value)} />
        <Label kind="detail" class="px-1 tabular-nums">
          {count()}
        </Label>
        <Button testID="log-pause" label={paused() ? "继续" : "暂停"} onPress={() => paused.set(!paused())} />
        <Button label={copied() ? "已复制" : "复制"} onPress={copy} />
      </PageBar>
      <List
        each={shown()}
        estimatedItemSize={24}
        initialScrollAtEnd
        maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 40 }}
        empty={<Empty text={nothing()} onClear={words() ? () => search.set("") : undefined} />}
      >
        {(line: () => LogLine) => (
          <View class="flex-row gap-3 px-4 py-0.5" onContextMenu={popup(() => menu(line()))}>
            <Label kind="note" class={`tabular-nums ${isToday() ? "w-16" : "w-28"}`}>
              {isToday() ? line().time : `${line().date.slice(5)} ${line().time}`}
            </Label>
            <Label kind="note" tone={levelTone(line().level)} class="w-12">
              {line().level}
            </Label>
            <If when={isFollowing()}>
              <Label kind="note" class="w-14 text-right tabular-nums">
                {line().after}
              </Label>
            </If>
            <Label kind="note" tone="strong" class="flex-1 select-text">
              {line().message}
            </Label>
            <If when={line().id && !isFollowing()}>
              <IconButton quiet small icon="route" label="只看这个连接" onPress={() => showLog(line().id)} />
            </If>
          </View>
        )}
      </List>
    </View>
  );
}

/** What can be asked next about a line. */
function menu(line: LogLine): MenuItem[] {
  return [
    { label: "只看这个连接", disabled: !line.id, onSelect: () => showLog(line.id) },
    {
      label: "看这一分钟的内核日志",
      disabled: !line.time,
      onSelect: () => showLog(`${line.date} ${line.time.slice(0, 5)}`),
    },
    { type: "separator" },
    { label: "复制这一行", onSelect: () => void Clipboard.writeText(asText(line)) },
  ];
}

const asText = (l: LogLine) =>
  [l.date, l.time, l.level, l.id && `[${l.id} ${l.after}]`, l.message].filter((part) => part !== "").join(" ");

/** Changes when lines were added. */
function mark(lines: LogLine[]): string {
  const last = lines.at(-1);
  return last ? `${lines.length} ${last.date} ${last.time} ${last.message}` : "";
}

function levelTone(level: string): LabelLook["tone"] {
  if (level === "WARN") return "warning";
  return ["ERROR", "FATAL", "PANIC"].includes(level) ? "danger" : "muted";
}
