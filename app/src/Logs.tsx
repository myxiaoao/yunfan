// The logs of the kernel and of the app, newest at the end.
import { cleanup, Clipboard, resource, signal, View, type Resource } from "nsh";
import { Kernel, type LogLine } from "app-native";
import { PageBar } from "./PageBar";
import { matches } from "./search";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { SearchField } from "./ui/field";
import { Label, type LabelLook } from "./ui/label";
import { Empty } from "./ui/layout";
import { List } from "./ui/list";

const REFRESH_MS = 1000;

type Source = "recent" | "problems" | "app";

const SOURCES: { value: Source; label: string; testID: string }[] = [
  { value: "recent", label: "内核", testID: "log-all" },
  // Of the last weeks, where the others are of the last minutes.
  { value: "problems", label: "警告和错误", testID: "log-problems" },
  { value: "app", label: "云帆", testID: "log-app" },
];

const READ = { recent: Kernel.logs, problems: Kernel.problems, app: Kernel.journal };

const search = signal("");
const source = signal<Source>("recent");

export function Logs() {
  const paused = signal(false);
  const copied = signal(false);
  const log: Resource<LogLine[]> = resource(source, async (from) => {
    const next = await READ[from]();
    const before = log();
    // An equal list would still draw the rows again.
    return before && mark(before) === mark(next) ? before : next;
  });
  const timer = setInterval(() => !paused() && log.refetch(), REFRESH_MS);
  cleanup(() => clearInterval(timer));

  const shown = () => (log() ?? []).filter((l) => matches(l.message, search()));
  const nothing = () => {
    if (!log()) return "";
    return log()!.length && search().trim() ? `没有符合「${search().trim()}」的日志` : "没有日志";
  };
  const copy = async () => {
    await Clipboard.writeText(
      shown()
        .map((l) => `${l.date} ${l.time} ${l.level} ${l.message}`)
        .join("\n"),
    );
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
        <SearchField value={search()} placeholder="搜索日志" onChange={({ value }) => search.set(value)} />
        <Button testID="log-pause" label={paused() ? "继续" : "暂停"} onPress={() => paused.set(!paused())} />
        <Button label={copied() ? "已复制" : "复制"} onPress={copy} />
      </PageBar>
      <List
        each={shown()}
        estimatedItemSize={24}
        initialScrollAtEnd
        maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 40 }}
        empty={<Empty text={nothing()} onClear={log()?.length && search().trim() ? () => search.set("") : undefined} />}
      >
        {(line: () => LogLine) => (
          <View class="flex-row gap-3 px-4 py-0.5">
            <Label kind="note" class={`tabular-nums ${source() === "recent" ? "w-16" : "w-28"}`}>
              {source() === "recent" ? line().time : `${line().date.slice(5)} ${line().time}`}
            </Label>
            <Label kind="note" tone={levelTone(line().level)} class="w-12">
              {line().level}
            </Label>
            <Label kind="note" tone="strong" class="flex-1 select-text">
              {line().message}
            </Label>
          </View>
        )}
      </List>
    </View>
  );
}

/** Changes when lines were added. */
function mark(lines: LogLine[]): string {
  const last = lines.at(-1);
  return last ? `${lines.length} ${last.date} ${last.time} ${last.message}` : "";
}

function levelTone(level: string): LabelLook["tone"] {
  if (level === "WARN") return "warning";
  return ["ERROR", "FATAL", "PANIC"].includes(level) ? "danger" : "muted";
}
