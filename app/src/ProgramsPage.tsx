// The programs that used the network, and where each goes: a rule of its own, or what the others say.
import { resource, signal, View } from "nsh";
import { Traffic, type Rule } from "app-native";
import { DoneNotice } from "./DoneNotice";
import { bytes } from "./format";
import { linesOf } from "./groups";
import { snapshot } from "./kernel";
import { PageBar } from "./PageBar";
import { addRule, isPaused, removeRule, rules, rulesProblem, saving, setTarget, targetName, targets } from "./rules";
import { areRulesOff, isBlind, ModeNotice, RightsNotice, ViewTabs } from "./RulesTabs";
import { matches } from "./search";
import { Clipped } from "./ui/clipped";
import { SearchField } from "./ui/field";
import { Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListRow } from "./ui/list";
import { Select } from "./ui/select";

const KIND = "process_name";
/** The days whose programs are listed. */
const DAYS = 30;

interface Program {
  name: string;
  /** Bytes in those days. */
  moved: number;
}

const search = signal("");

/** The rules about one program each that count. */
const programRules = () => rules().filter((r) => r.simple?.kind === KIND && !isPaused(r.group));
const ruleOf = (name: string): Rule | undefined => programRules().find((r) => r.simple?.value === name);

/** Gives a program a way of its own, or with `null` takes it back. */
function send(name: string, target: string | null) {
  const rule = ruleOf(name);
  if (target === null) return rule && void removeRule(rule);
  if (rule) return void setTarget(rule.key, target);
  // Beside the others of its kind, whose place the user may have chosen with care.
  void addRule({ condition: { kind: KIND, value: name }, target, group: programRules()[0]?.group });
}

export function ProgramsPage() {
  const seen = resource(() => Traffic.summary(DAYS));
  const programs = (): Program[] => {
    const moved = (seen()?.programs ?? [])
      .filter((p) => p.name !== "")
      .map((p) => ({ name: p.name, moved: p.upload + p.download }));
    const quiet = programRules()
      .map((r) => r.simple!.value)
      .filter((name) => !moved.some((p) => p.name === name))
      .map((name) => ({ name, moved: 0 }));
    return [...moved, ...quiet].filter((p) => matches(p.name, search()));
  };
  const nothing = () => {
    if (!seen()) return "";
    if (search().trim()) return `没有符合「${search().trim()}」的软件`;
    return isBlind() ? "授权后，这里会列出上网的软件。" : "还没有软件通过云帆上网";
  };
  return (
    <View class="flex-1">
      <PageBar>
        <ViewTabs />
        <SearchField value={search()} placeholder="搜索软件" onChange={({ value }) => search.set(value)} />
        <Label kind="detail" class="px-1 tabular-nums">
          {saving() ? "正在保存" : `最近 ${DAYS} 天 ${programs().length} 个`}
        </Label>
      </PageBar>
      <Above when={areRulesOff() || isBlind() || rulesProblem() !== ""}>
        <ModeNotice />
        <RightsNotice />
        <Problem text={rulesProblem()} />
      </Above>
      <List
        each={programs()}
        estimatedItemSize={37}
        keyExtractor={(p: Program) => p.name}
        empty={<Empty text={nothing()} onClear={search().trim() ? () => search.set("") : undefined} />}
      >
        {(program: () => Program) => <ProgramRow of={program()} />}
      </List>
      <DoneNotice />
    </View>
  );
}

function ProgramRow(props: { of: Program }) {
  const name = () => props.of.name;
  /** Where its open connections go. */
  const ways = () => {
    const chains = snapshot().connections.filter((c) => (c.app || c.process) === name());
    return [...new Set(chains.map((c) => linesOf(c.chain[0] ?? "").title))].join("、");
  };
  const choices = () => [
    { value: null as string | null, label: "按其他规则" },
    ...targets().map((t) => ({ value: t as string | null, label: targetName(t) })),
  ];
  return (
    <ListRow divided>
      <Clipped class="w-56" text={name()} />
      <Clipped kind="note" class="flex-1" text={ways() ? `正在走 ${ways()}` : ""} />
      <Label kind="note" class="w-20 text-end tabular-nums">
        {props.of.moved ? bytes(props.of.moved) : ""}
      </Label>
      <View class="w-32 items-end">
        <Select
          testID={`program-${name()}`}
          accessibilityLabel={`${name()} 的去向`}
          quiet
          disabled={saving()}
          of={choices()}
          value={ruleOf(name())?.target ?? null}
          onChange={({ value }) => send(name(), value)}
        />
      </View>
    </ListRow>
  );
}
