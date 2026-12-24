// The kernel's log, newest at the end.
import { cleanup, Clipboard, List, resource, signal, Text, View, type Resource } from "nsh";
import { Kernel, type LogLine } from "app-native";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { SearchField } from "./ui/field";
import { Empty } from "./ui/layout";

const REFRESH_MS = 1000;

type Source = "recent" | "problems";

const SOURCES: { value: Source; label: string; testID: string }[] = [
  { value: "recent", label: "全部", testID: "log-all" },
  // Of the last weeks, where the others are of the last minutes.
  { value: "problems", label: "警告和错误", testID: "log-problems" },
];

const search = signal("");
const source = signal<Source>("recent");

export function Logs() {
  const paused = signal(false);
  const copied = signal(false);
  const log: Resource<LogLine[]> = resource(source, async (from) => {
    const next = await (from === "problems" ? Kernel.problems() : Kernel.logs());
    const before = log();
    // An equal list would still draw the rows again.
    return before && mark(before) === mark(next) ? before : next;
  });
  const timer = setInterval(() => !paused() && log.refetch(), REFRESH_MS);
  cleanup(() => clearInterval(timer));

  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return (log() ?? []).filter((l) => l.message.toLowerCase().includes(wanted));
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
    <View class="flex-1 gap-2">
      <View class="flex-row items-center gap-2 px-4">
        <SearchField value={search()} placeholder="搜索日志" onChange={({ value }) => search.set(value)} />
        <Tabs
          accessibilityLabel="日志范围"
          of={SOURCES}
          value={source()}
          onChange={({ value }) => {
            source.set(value);
            paused.set(false);
          }}
        />
        <Button testID="log-pause" label={paused() ? "继续" : "暂停"} onPress={() => paused.set(!paused())} />
        <Button label={copied() ? "已复制" : "复制"} onPress={copy} />
      </View>
      <List
        class="flex-1"
        each={shown()}
        estimatedItemSize={24}
        initialScrollAtEnd
        maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 40 }}
        empty={<Empty text="没有日志" />}
      >
        {(line: () => LogLine) => (
          <View class="flex-row gap-3 px-4 py-0.5">
            <Text class={`text-xs text-muted-foreground ${source() === "problems" ? "w-28" : "w-16"}`}>
              {source() === "problems" ? `${line().date.slice(5)} ${line().time}` : line().time}
            </Text>
            <Text class={`w-12 text-xs ${levelColor(line().level)}`}>{line().level}</Text>
            <Text class="flex-1 text-xs text-foreground select-text">{line().message}</Text>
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

function levelColor(level: string): string {
  if (level === "WARN") return "text-warning";
  return ["ERROR", "FATAL", "PANIC"].includes(level) ? "text-destructive" : "text-muted-foreground";
}
