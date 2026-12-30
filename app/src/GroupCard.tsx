// One policy group in full, with its members to choose from, and what the page looks for among them.
import { computed, signal, View, windowSize } from "nsh";
import type { Group, Member } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { exitCountries, exitCountry, exitDetail, exitLine, exitWords, sharedExit } from "./exits";
import { delayText, rate } from "./format";
import { clauses, counted, t } from "./i18n";
import { ALL, mainWay, mode, select, test, tested, testing, testNode } from "./kernel";
import {
  arrange,
  bySource,
  isNode,
  kindOfWay,
  lacksNodes,
  linesOf,
  nodeBehind,
  orderOf,
  type Order,
  type Source,
  whyOf,
} from "./groups";
import { testsInWords, testsOf } from "./history";
import { showNodeCode } from "./codes";
import { hideNode } from "./subscriptions";
import { addNodes, editPolicy, removePolicy, savingPolicy } from "./policies";
import { targetName } from "./rules";
import { matches } from "./search";
import { settings } from "./settings";
import { Button, CardsTitle, ChosenMark, Option, Options } from "./ui/button";
import { Marks } from "./ui/chart";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { Label, type LabelLook } from "./ui/label";
import { popup } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { WayMark } from "./ui/way";

export const byDelay = signal(true);
export const search = signal("");

/** The country the nodes shown come out in, or empty for all. */
export const place = signal("");
/** Those to choose from: with one there is nothing to choose. */
export const places = () => (exitCountries().length > 1 ? exitCountries() : []);
/** Not one that no node comes out in any more. */
export const placeWanted = () => (places().some((p) => p.country === place()) ? place() : "");

export const wanted = () => search().trim() || placeWanted();
export const isWanted = (member: Member) =>
  matches(`${member.name} ${targetName(member.name)} ${exitWords(member.name)}`, search()) &&
  (!placeWanted() || exitCountry(member.name) === placeWanted());

export const isTestingAll = () => testing().includes(ALL);
export const isTesting = (group: string) => isTestingAll() || testing().includes(group);

/** Below the first a node is fast, and above the second it is slow. To connect takes a few answers more. */
const limits = () => (settings().delayConnects ? { fast: 500, slow: 1200 } : { fast: 200, slow: 500 });
/** The width of the window that holds the last tests beside a name. */
export const ROOM_FOR_TESTS = 1240;

export const groupActions = (name: string): MenuItem[] => [
  { label: t("nodes.editGroup"), onSelect: () => void editPolicy(name) },
  { type: "separator" },
  { label: t("common.remove"), destructive: true, onSelect: () => void remove(name) },
];

async function remove(name: string) {
  const goOn = await confirm({
    title: t("nodes.askRemove", { name }),
    description: t("nodes.askRemoveDetail"),
    action: t("common.delete"),
  });
  if (goOn) await removePolicy(name);
}

export function GroupCard(props: { group: Group }) {
  const name = () => props.group.name;
  const automatic = () => {
    if (props.group.bySpeed) return t("nodes.fastest");
    return props.group.selectable ? "" : t("nodes.automatic");
  };
  const locked = () => (props.group.locked ? t("nodes.locked") : "");
  /** What is chosen, and the node that comes to when it is another group. */
  const leadsTo = () => {
    const { now } = props.group;
    const node = nodeBehind(now);
    return node === now ? targetName(now) : `${now} → ${linesOf(node).title}`;
  };
  /** How its nodes did, all of them and not only those in sight. */
  const summary = () => {
    const nodes = props.group.members.filter(isNode);
    if (!nodes.length) return counted("item", props.group.members.length);
    const answered = nodes.flatMap((n) => (n.delay ? [n.delay] : []));
    return clauses([
      counted("node", nodes.length),
      answered.length ? t("nodes.answering", { count: answered.length }) : "",
      answered.length ? t("nodes.quickest", { delay: delayText(Math.min(...answered)) }) : "",
    ]);
  };
  const order = computed((before: Order | undefined) => orderOf(props.group, byDelay(), tested(), before));
  const showSilent = signal(false);
  const showAll = signal(false);
  const arranged = computed(() =>
    arrange(props.group, order(), {
      fits: isWanted,
      isSearch: search().trim() !== "",
      showSilent: showSilent(),
      showAll: showAll(),
    }),
  );
  const members = () => arranged().all;
  const shown = () => arranged().shown;
  /** Those folded away, which come back as soon as they answer. */
  const silent = () => arranged().silent;
  const isAdding = signal(false);
  const add = async () => {
    isAdding.set(true);
    await addNodes([name()]);
    isAdding.set(false);
  };
  /** Other groups and the direct way. */
  const others = () => shown().filter((m) => !isNode(m));
  const sources = computed(() => bySource(shown()));
  /** How many nodes each subscription has here, and what their exits have in common, to say it once. */
  const about = computed(
    () =>
      new Map(
        bySource(members()).map(({ name, nodes }) => [
          name,
          { count: nodes.length, exit: sharedExit(nodes.map((n) => n.name)) },
        ]),
      ),
  );
  const memberCard = (member: () => Member, note: () => string, under?: () => string) => (
    <MemberCard
      member={member()}
      note={note()}
      under={under?.()}
      speed={props.group.bySpeed ? (member().speed ?? 0) : null}
      chosen={member().name === props.group.now}
      onPress={() => select(name(), member().name)}
    />
  );
  return (
    <View class="gap-3">
      <View class="flex-row items-start gap-3" onContextMenu={popup(() => groupActions(name()))}>
        <View class="min-w-0 flex-1 gap-0.5">
          <Clipped kind="page" text={name()} />
          <Label kind="detail" class="truncate">
            {leadsTo() + automatic() + locked()}
          </Label>
          <Label kind="note" class="tabular-nums">
            {summary()}
          </Label>
        </View>
        <Button
          testID={`test-${name()}`}
          label={t("nodes.test")}
          accessibilityLabel={t("nodes.testOf", { name: name() })}
          busy={isTesting(name())}
          onPress={() => test(name())}
        />
        <Dropdown
          testID={`policy-more-${name()}`}
          accessibilityLabel={t("nodes.moreFor", { name: name() })}
          disabled={savingPolicy()}
          items={groupActions(name())}
        />
      </View>
      <If when={mode() === "rule" && name() === mainWay()}>
        <Label kind="note">{t("nodes.isMain")}</Label>
      </If>
      <Options cards accessibilityLabel={t("nodes.routeOf", { name: name() })} disabled={!props.group.selectable}>
        <Each of={others()} key={(m: Member) => m.name}>
          {(member) => memberCard(member, () => linesOf(member().name).source)}
        </Each>
        <Each of={sources()} key={(s: Source) => s.name}>
          {(source) => {
            const shared = () => about().get(source().name)?.exit ?? "";
            return (
              <>
                <CardsTitle>
                  <Label kind="note" tone="strong">
                    {source().name}
                  </Label>
                  <Label kind="note" class="tabular-nums">
                    {t("nodes.exits", { count: about().get(source().name)?.count ?? 0 })}
                  </Label>
                  <If when={shared()}>{(exit) => <Clipped kind="note" class="flex-1" text={exit()} />}</If>
                </CardsTitle>
                <Each of={source().nodes} key={(m: Member) => m.name}>
                  {(member) =>
                    memberCard(
                      member,
                      () => (shared() ? "" : exitLine(member().name)),
                      () => clauses([source().name, shared()]),
                    )
                  }
                </Each>
              </>
            );
          }}
        </Each>
      </Options>
      <If when={lacksNodes(props.group)}>
        <View class="flex-row items-center gap-3">
          <Button
            testID={`add-nodes-${name()}`}
            label={t("nodes.pick")}
            accessibilityLabel={t("nodes.pickOf", { name: name() })}
            busy={isAdding()}
            disabled={savingPolicy()}
            onPress={add}
          />
          <Label kind="note" class="flex-1">
            {t("nodes.pickDetail")}
          </Label>
        </View>
      </If>
      <If when={members().length > shown().length || silent().length}>
        <View class="flex-row items-center gap-2">
          <If when={members().length > shown().length}>
            <Button
              testID={`all-${name()}`}
              label={t("nodes.showAll", { count: members().length })}
              onPress={() => {
                glide();
                showAll.set(true);
              }}
            />
          </If>
          <If when={silent().length}>
            <Button
              testID={`silent-${name()}`}
              variant="ghost"
              size="sm"
              label={t(showSilent() ? "nodes.foldSilent" : "nodes.showSilent", {
                nodes: counted("node", silent().length),
              })}
              expanded={showSilent()}
              onPress={() => {
                glide();
                showSilent.set(!showSilent());
              }}
            />
          </If>
        </View>
      </If>
    </View>
  );
}

/** `note` is what tells it from the others besides its name, or empty, and `under` what its title says.
 * `speed` is that of a group that goes by it, 0 before it is known. */
function MemberCard(props: {
  member: Member;
  note: string;
  under?: string;
  speed: number | null;
  chosen: boolean;
  onPress: () => void;
}) {
  /** Why it cannot answer says more than where it came out before. */
  const note = () => (props.member.delay === 0 && whyOf(props.member)) || props.note;
  /** Its name with that of its subscription, and what was found of its exit or where a group leads. */
  const detail = () =>
    [targetName(props.member.name), exitDetail(props.member.name) || note()].filter((l) => l !== "").join("\n");
  const tests = () => testsOf(props.member.name);
  const actions = (): MenuItem[] => [
    { label: t("nodes.test"), onSelect: () => void testNode(props.member.name) },
    { label: t("codes.show"), onSelect: () => showNodeCode(props.member.name) },
    { type: "separator" },
    { label: t("nodes.hide"), onSelect: () => void hideNode(props.member.name) },
  ];
  return (
    <Option
      card
      testID={`member-${props.member.name}`}
      accessibilityDescription={props.under}
      onContextMenu={isNode(props.member) ? popup(actions) : undefined}
      selected={props.chosen}
      onPress={props.onPress}
    >
      <View class="flex-row items-baseline gap-2">
        <If when={!isNode(props.member)}>
          <View class="self-center">
            <WayMark of={kindOfWay(props.member.name)} />
          </View>
        </If>
        <Clipped
          kind={props.member.delay === 0 ? "detail" : "body"}
          class="flex-1"
          text={linesOf(props.member.name).title}
          detail={detail()}
        />
        <If when={props.chosen}>
          <View class="self-center">
            <ChosenMark />
          </View>
        </If>
        <If when={tests().length && windowSize().width >= ROOM_FOR_TESTS}>
          <View class="self-center">
            <Marks
              of={tests().map((ms) => ({ size: ms ? ms / limits().slow : 1, tone: toneOf(ms) }))}
              hint={testsInWords(tests())}
            />
          </View>
        </If>
        <If when={testing().includes(props.member.name)}>
          <Label kind="note">{t("nodes.testing")}</Label>
        </If>
        <If when={props.member.delay != null && !testing().includes(props.member.name)}>
          <Label kind="note" tone={delayTone(props.member.delay ?? 0)} class="tabular-nums">
            {delayText(props.member.delay ?? 0)}
          </Label>
        </If>
      </View>
      <If when={note()}>{(note) => <Clipped kind="note" text={note()} detail={detail()} />}</If>
      {/* There before it is known too, or the cards would grow under the pointer. */}
      <If when={props.speed != null}>
        <Label kind="note" class="tabular-nums">
          {t("nodes.speed", { rate: rate(props.speed ?? 0) })}
        </Label>
      </If>
    </Option>
  );
}

/** Red is for a node that does not answer: a slow one still works. */
const delayTone = (ms: number): LabelLook["tone"] => toneOf(ms);
function toneOf(ms: number) {
  if (ms === 0) return "danger";
  if (ms < limits().fast) return "success";
  return ms < limits().slow ? "muted" : "warning";
}
