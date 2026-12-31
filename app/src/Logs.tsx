// The logs of the kernel and of the app, newest at the end. A search goes through all that is kept.
import { Clipboard, resource, signal, View, type Resource } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { Kernel, type LogLine } from "app-native";
import { counted, t } from "./i18n";
import { openPage } from "./navigation";
import { keepLooking } from "./seen";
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
  {
    value: "recent",
    get label() {
      return t("logs.kernel");
    },
    testID: "log-all",
  },
  // Of the last week, where the others are of the last minutes.
  {
    value: "problems",
    get label() {
      return t("logs.problems");
    },
    testID: "log-problems",
  },
  {
    value: "app",
    get label() {
      return t("logs.app");
    },
    testID: "log-app",
  },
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
  keepLooking(() => !paused() && log.refetch(), REFRESH_MS);

  const shown = () => log() ?? [];
  const nothing = () => {
    if (!log()) return "";
    return words() ? t("logs.noMatch", { text: words() }) : t("logs.none");
  };
  const count = () =>
    shown().length < LIMIT ? counted("line", shown().length) : t("logs.latest", { lines: counted("line", LIMIT) });
  /** The lines of the last minutes need no date. */
  const isToday = () => source() === "recent" && !words();
  const copy = async () => {
    await Clipboard.writeText(shown().map(asText).join("\n"));
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.logs")}
        about={count()}
        below={
          <>
            <Tabs
              accessibilityLabel={t("logs.sources")}
              of={SOURCES}
              value={source()}
              onChange={({ value }) => {
                source.set(value);
                paused.set(false);
              }}
            />
            <SearchField value={search()} placeholder={t("logs.search")} onChange={({ value }) => search.set(value)} />
          </>
        }
      >
        <Button
          testID="log-pause"
          label={paused() ? t("logs.resume") : t("logs.pause")}
          onPress={() => paused.set(!paused())}
        />
        <Button label={copied() ? t("common.copied") : t("logs.copy")} onPress={copy} />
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
              <IconButton
                testID="log-follow"
                quiet
                small
                icon="route"
                label={t("logs.follow")}
                onPress={() => showLog(line().id)}
              />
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
    { label: t("logs.follow"), disabled: !line.id, onSelect: () => showLog(line.id) },
    {
      label: t("logs.minute"),
      disabled: !line.time,
      // With the colon after the minute: `19:18` is in `08:19:18` too.
      onSelect: () => showLog(`${line.date} ${line.time.slice(0, 6)}`),
    },
    { type: "separator" },
    { label: t("logs.copyLine"), onSelect: () => void Clipboard.writeText(asText(line)) },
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
