// The programs that used the network, and where each goes: a rule of its own, or what the others say.
import { resource, signal, View } from "nsh";
import { Traffic, type Rule } from "app-native";
import { DoneNotice } from "./DoneNotice";
import { bytes } from "./format";
import { kindOfWay, linesOf } from "./groups";
import { counted, listed, t } from "./i18n";
import { snapshot } from "./kernel";
import { PageBar } from "./PageBar";
import { addRule, isPaused, removeRule, rules, rulesProblem, saving, setTarget, targetName, targets } from "./rules";
import { areRulesOff, isBlind, ModeNotice, RightsNotice, ViewTabs } from "./RulesTabs";
import { matches } from "./search";
import { Clipped } from "./ui/clipped";
import { SearchField } from "./ui/field";
import { Baseline, Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListRow } from "./ui/list";
import { Select } from "./ui/select";
import { WayMark } from "./ui/way";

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
    if (search().trim()) return t("programsPage.noMatch", { text: search().trim() });
    return isBlind() ? t("programsPage.needsPermission") : t("programsPage.none");
  };
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.rules")}
        about={
          saving()
            ? t("common.saving")
            : t("programsPage.recent", { programs: counted("program", programs().length), days: DAYS })
        }
        below={
          <>
            <ViewTabs />
            <SearchField
              value={search()}
              placeholder={t("programsPage.search")}
              onChange={({ value }) => search.set(value)}
            />
          </>
        }
      />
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
    return listed([...new Set(chains.map((c) => linesOf(c.chain[0] ?? "").title))]);
  };
  const choices = () => [
    { value: null as string | null, label: t("programsPage.byRules") },
    ...targets().map((t) => ({ value: t as string | null, label: targetName(t) })),
  ];
  return (
    <ListRow divided>
      <Baseline>
        <Clipped class="w-56" text={name()} />
        <Clipped kind="note" class="flex-1" text={ways() ? t("programsPage.now", { ways: ways() }) : ""} />
        <Label kind="note" class="w-20 text-end tabular-nums">
          {props.of.moved ? bytes(props.of.moved) : ""}
        </Label>
      </Baseline>
      <View class="w-36 flex-row items-center">
        <WayMark of={kindOfWay(ruleOf(name())?.target ?? "")} off={!ruleOf(name())} />
        <Select
          testID={`program-${name()}`}
          accessibilityLabel={t("programsPage.routeOf", { name: name() })}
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
