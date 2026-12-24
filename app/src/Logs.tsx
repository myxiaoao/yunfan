// The kernel's log, newest at the end.
import { cleanup, Clipboard, List, signal, Text, View } from "nsh";
import { Kernel, type LogLine } from "app-native";
import { Action, Choice, Empty, Search } from "./controls";

const REFRESH_MS = 1000;
const PROBLEMS = ["WARN", "ERROR", "FATAL", "PANIC"];

const search = signal("");
const onlyProblems = signal(false);

export function Logs() {
  const lines = signal<LogLine[]>([]);
  const paused = signal(false);
  const copied = signal(false);
  const read = async () => {
    if (paused()) return;
    const next = await Kernel.logs().catch(() => null);
    if (next && mark(next) !== mark(lines())) lines.set(next);
  };
  void read();
  const timer = setInterval(read, REFRESH_MS);
  cleanup(() => clearInterval(timer));

  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return lines().filter(
      (l) => (!onlyProblems() || PROBLEMS.includes(l.level)) && l.message.toLowerCase().includes(wanted),
    );
  };
  const copy = async () => {
    await Clipboard.writeText(shown().map((l) => `${l.time} ${l.level} ${l.message}`).join("\n"));
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  return (
    <View class="flex-1 gap-2">
      <View class="flex-row items-center gap-2 px-4">
        <Search value={search()} placeholder="搜索日志" onChange={(v) => search.set(v)} />
        <Choice testID="log-all" label="全部" chosen={!onlyProblems()} onPress={() => onlyProblems.set(false)} />
        <Choice testID="log-problems" label="警告和错误" chosen={onlyProblems()} onPress={() => onlyProblems.set(true)} />
        <Action testID="log-pause" label={paused() ? "继续" : "暂停"} onPress={() => paused.set(!paused())} />
        <Action label={copied() ? "已复制" : "复制"} onPress={copy} />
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
            <Text class="w-16 text-xs text-muted-foreground">{line().time}</Text>
            <Text class={`w-12 text-xs ${levelColor(line().level)}`}>{line().level}</Text>
            <Text class="flex-1 text-xs text-foreground">{line().message}</Text>
          </View>
        )}
      </List>
    </View>
  );
}

/** Changes when lines were added. */
function mark(lines: LogLine[]): string {
  const last = lines.at(-1);
  return last ? `${lines.length} ${last.time} ${last.message}` : "";
}

function levelColor(level: string): string {
  if (level === "WARN") return "text-amber-600";
  return PROBLEMS.includes(level) ? "text-red-600" : "text-muted-foreground";
}
