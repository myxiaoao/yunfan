// The cards of the first page that sum up another one, each with the way there.
import { appInfo, effect, signal, View, type JSX } from "nsh";
import { Subscriptions, type Connection, type Group, type Share, type TrafficSummary } from "app-native";
import { maker } from "./ConnectionDetails";
import { feed, isTight, showsAll, view, type Feed } from "./connection-view";
import { checkExits, checkingExits, exitsProblem, servicesOf, type Service } from "./exits";
import { bytes, date, delayText, recent, versionText } from "./format";
import { alikeGroups, currentNode, delayOf, kindOfWay, linesOf, nodeBehind } from "./groups";
import { clauses, counted, t } from "./i18n";
import { groups, isRunning, loadMemory, memory, restart, restarting, snapshot } from "./kernel";
import { openPage } from "./navigation";
import { keepLooking } from "./seen";
import { showGroup } from "./policies";
import { restartApp } from "./relaunch";
import { isNearlyUsed } from "./reminders";
import { act, busy, subscriptions } from "./subscriptions";
import { Bars, daysOf, mostOf, nameOfProgram, sum, wayOfNode } from "./TrafficView";
import { Button, IconButton, Tile } from "./ui/button";
import { ChartKeys, DayChart, Split, type Part } from "./ui/chart";
import { Tabs } from "./ui/choice";
import { Clipped, Hint } from "./ui/clipped";
import { Icon } from "./ui/icon";
import { Baseline, Figure, Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Card, Panel } from "./ui/surface";
import { Water } from "./ui/scene";
import { WayMark } from "./ui/way";
import { installed, isMissing } from "./updates";

/** What stands for what is not known, or not there. */
const NONE = "–";
/** As high as a line of a list. */
const LINE = 28;
/** As many groups as are shown by themselves. */
const LINES = 10;
const NAMED = 5;
/** How much went through today, and how much of it through nodes. */
export function TodayCard(props: { of: TrafficSummary | null }) {
  const total = () => (props.of ? sum(props.of) : 0);
  const parts = (): Part[] => {
    const nodes = props.of?.nodes ?? [];
    const amountOf = (way: Part["way"]) =>
      nodes.filter((s) => wayOfNode(s) === way).reduce((all, s) => all + sum(s), 0);
    const part = (way: Part["way"], name: string, amount: number) => ({ way, name, amount, text: bytes(amount) });
    const [node, direct] = [amountOf("node"), amountOf("direct")];
    // The shortest connections count towards the total alone.
    const rest = Math.max(0, total() - node - direct);
    return [
      part("node", t("overview.byNode"), node),
      part("direct", t("target.direct"), direct),
      ...(rest ? [{ ...part("rest", t("overview.rest"), rest), detail: t("overview.restDetail") }] : []),
    ];
  };
  const seeTraffic = () => {
    view.set("traffic");
    openPage("connections");
  };
  return (
    <Panel
      icon="chartColumn"
      title={t("overview.today")}
      end={<Button testID="see-traffic" size="sm" label={t("overview.seeTraffic")} onPress={seeTraffic} />}
    >
      <If when={total() > 0} else={<Quiet text={props.of ? t("overview.noTraffic") : ""} />}>
        <Figure text={bytes(total())} />
        <Split of={parts()} tight={isTight()} />
      </If>
    </Panel>
  );
}

/** Said in a card in the place of what is not there. */
const Quiet = (props: { text: string; children?: JSX.Element }) => (
  <View class="items-start gap-2 pt-1">
    <Label kind="detail">{props.text}</Label>
    {props.children}
  </View>
);

/** The subscription the node in use is from, or else the first one. */
export function SubscriptionCard(props: { today: TrafficSummary | null }) {
  const shown = () => {
    const inUse = subscriptions().filter((s) => s.enabled);
    const source = linesOf(currentNode()?.name ?? "").source;
    return inUse.find((s) => s.name === source) ?? inUse[0] ?? subscriptions()[0];
  };
  return (
    <If when={shown()}>
      {(s) => {
        const share = () => (s().total && s().used != null ? s().used! / s().total! : null);
        const left = () => Math.max(0, (s().total ?? 0) - (s().used ?? 0));
        const isOfIt = (name: string) => linesOf(name).source === s().name;
        const today = () =>
          (props.today?.nodes ?? []).filter((n) => isOfIt(n.name)).reduce((all, n) => all + sum(n), 0);
        const quickest = () => {
          const members = groups().flatMap((g) => g.members);
          const delays = members.filter((m) => m.delay && isOfIt(m.name)).map((m) => m.delay!);
          return delays.length ? t("overview.quickest", { delay: delayText(Math.min(...delays)) }) : "";
        };
        const until = () => {
          if (s().expire == null)
            return s().updated == null ? "" : t("subscriptionsPage.updated", { time: recent(s().updated!) });
          const isOver = s().expire! <= Date.now();
          return t(isOver ? "subscriptionsPage.expired" : "subscriptionsPage.expires", { date: date(s().expire!) });
        };
        return (
          <Panel
            icon="rss"
            title={s().name}
            behind={
              <If when={share() != null}>
                <Water share={1 - share()!} short={isNearlyUsed(s())} />
              </If>
            }
            end={
              <If when={!s().manual}>
                <View class="-me-2">
                  <IconButton
                    quiet
                    testID="update-shown"
                    icon="restart"
                    label={t("subscriptionsPage.updateOf", { name: s().name })}
                    busy={busy().includes(s().id)}
                    onPress={() => void act(s().id, () => Subscriptions.update(s().id))}
                  />
                </View>
              </If>
            }
          >
            <If when={share() != null} else={<Figure text={counted("node", s().nodes.length)} />}>
              <Figure text={bytes(left())} />
              <Label kind="note" class="tabular-nums">
                {t("overview.leftOf", { total: bytes(s().total!) })}
              </Label>
            </If>
            <If when={s().error}>{(why) => <Clipped kind="note" tone="danger" text={why()} />}</If>
            <Each
              of={[
                share() == null ? quickest() : "",
                today() ? t("overview.usedToday", { size: bytes(today()) }) : "",
                until(),
              ].filter(Boolean)}
            >
              {(line) => (
                <Label kind="note" class="tabular-nums">
                  {line}
                </Label>
              )}
            </Each>
            <View class="flex-1 justify-end">
              <View class="flex-row">
                <Button
                  testID="see-all-subscriptions"
                  size="sm"
                  label={t("overview.allSubscriptions")}
                  onPress={() => openPage("subscriptions")}
                />
              </View>
            </View>
          </Panel>
        );
      }}
    </If>
  );
}

/** Which services take visitors from where the node in use comes out. */
export function ServicesCard() {
  const node = () => (isRunning() ? (currentNode()?.name ?? "") : "");
  const found = () => servicesOf(node());
  const isNode = () => node() !== "" && kindOfWay(node()) === "node";
  return (
    <Panel
      icon="circleCheck"
      title={t("overview.services")}
      end={
        <If when={found().length}>
          <CheckExits quiet />
        </If>
      }
    >
      <If
        when={found().length}
        else={
          <Quiet text={isNode() ? t("overview.notChecked") : t("overview.needsNode")}>
            <If when={isNode()}>
              <CheckExits />
            </If>
          </Quiet>
        }
      >
        <View class="flex-row flex-wrap gap-x-5 gap-y-1">
          <Each of={found()} key={(s: Service) => s.name}>
            {(service) => (
              <View class="flex-row items-center gap-1.5">
                <If when={service().works}>
                  <Icon name="check" size="sm" class="tint-success" />
                </If>
                <Label kind="detail" tone={service().works ? "strong" : undefined}>
                  {service().name}
                </Label>
                <If when={!service().works}>
                  <Label kind="note">{t(service().works === false ? "overview.refused" : "overview.unclear")}</Label>
                </If>
              </View>
            )}
          </Each>
        </View>
      </If>
      <Problem text={exitsProblem()} />
    </Panel>
  );
}

/** Looks where the nodes come out, which nothing does by itself. */
const CheckExits = (props: { quiet?: boolean }) => (
  <If
    when={props.quiet}
    else={
      <Button
        testID="check-exits"
        size="sm"
        label={t("overview.checkExits")}
        busy={checkingExits()}
        onPress={() => void checkExits()}
      />
    }
  >
    <View class="-me-2">
      <IconButton
        quiet
        testID="check-exits-again"
        icon="restart"
        label={t("overview.checkExits")}
        busy={checkingExits()}
        onPress={() => void checkExits()}
      />
    </View>
  </If>
);

const MEMORY_MS = 3000;

/** How much memory the kernel and the app take, and starting each of them anew: a line at the end of the page. */
export function Programs() {
  effect(() => {
    // Also as the kernel comes and goes.
    isRunning();
    void loadMemory();
  });
  keepLooking(loadMemory, MEMORY_MS);
  const upTo = () => (memory()?.kernelWithShared ? "≤ " : "");
  return (
    <View class="flex-row flex-wrap items-center justify-center gap-x-6">
      <If when={!isMissing()}>
        <Program
          name={`sing-box ${versionText(installed())}`.trim()}
          used={memory()?.kernel ? upTo() + bytes(memory()!.kernel!) : NONE}
          about={memory()?.kernelWithShared ? t("sidebar.sharedMemory") : t("sidebar.ownMemory")}
        >
          <IconButton
            quiet
            testID="restart-kernel"
            icon="restart"
            label={t("sidebar.restartKernel")}
            busy={restarting()}
            disabled={!isRunning()}
            onPress={() => void restart()}
          />
        </Program>
      </If>
      <Program
        name={t("settingsPage.version", { version: versionText(appInfo().version) }).trim()}
        used={memory()?.app ? bytes(memory()!.app) : NONE}
        about={t("sidebar.ownMemory")}
      >
        <IconButton
          quiet
          testID="restart-app"
          icon="restart"
          label={t("sidebar.restartApp")}
          onPress={() => void restartApp()}
        />
      </Program>
    </View>
  );
}

function Program(props: { name: string; used: string; about: string; children?: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-1">
      <Baseline class="gap-2">
        <Label kind="note" tone="strong">
          {props.name}
        </Label>
        <Clipped
          kind="note"
          class="tabular-nums"
          text={t("overview.memory", { size: props.used })}
          detail={props.used === NONE ? "" : props.about}
        />
      </Baseline>
      {props.children}
    </View>
  );
}

const connectionsTitle = () => {
  const open = snapshot().connections.length;
  return open ? counted("connection", open) : t("page.connections");
};

/** What goes on now, or how it was today and in the last days: one of them at a time. */
export function FeedCard(props: { today: TrafficSummary | null; week: Share[]; length: number }) {
  const views = (): { value: Feed; label: string; testID: string }[] => [
    { value: "connections", label: connectionsTitle(), testID: "feed-connections" },
    { value: "programs", label: t("overview.programs"), testID: "feed-programs" },
    { value: "week", label: t("trafficView.week"), testID: "feed-week" },
  ];
  return (
    <Card class="min-h-72 grow gap-3 p-4 pt-3">
      <Tabs
        accessibilityLabel={t("overview.lists")}
        of={views()}
        value={feed()}
        onChange={({ value }) => feed.set(value)}
      />
      <If when={feed() === "connections"}>
        <Busiest />
      </If>
      <If when={feed() === "programs"}>
        <ProgramsToday of={props.today} />
      </If>
      <If when={feed() === "week"}>
        <Days of={props.week} length={props.length} />
      </If>
    </Card>
  );
}

/** The same in a card each, for a window with room for all of them. */
export const ConnectionsCard = () => (
  <Panel icon="arrowLeftRight" title={connectionsTitle()} class="grow">
    <Busiest />
  </Panel>
);
export const ProgramsCard = (props: { of: TrafficSummary | null }) => (
  <Panel icon="laptop" title={t("overview.programs")}>
    <ProgramsToday of={props.of} />
  </Panel>
);
export const WeekCard = (props: { of: Share[]; length: number }) => (
  <Panel icon="chartColumn" title={t("trafficView.week")} class="grow" end={<ChartKeys />}>
    <Days of={props.of} length={props.length} />
  </Panel>
);

const ProgramsToday = (props: { of: TrafficSummary | null }) => (
  <Bars
    of={props.of?.programs.slice(0, NAMED) ?? []}
    name={nameOfProgram}
    empty={props.of && sum(props.of) ? t("overview.tooShort") : t("overview.noTraffic")}
  />
);

function Days(props: { of: Share[]; length: number }) {
  const days = () =>
    daysOf(props.of, props.length, true).map((d) => ({ ...d, text: d.down + d.up ? bytes(d.down + d.up) : "" }));
  return (
    <If when={mostOf(days()) > 0} else={<Label kind="detail">{t("trafficView.none")}</Label>}>
      <DayChart accessibilityLabel={t("trafficView.week")} of={days()} />
    </If>
  );
}

/** Those that moved the most: an order that holds still, as the speeds of now do not. */
function Busiest() {
  const height = signal(0);
  const moved = (c: Connection) => c.downloadTotal + c.uploadTotal;
  const shown = () =>
    [...snapshot().connections].sort((a, b) => moved(b) - moved(a)).slice(0, Math.floor(height() / LINE));
  const seeAll = () => {
    view.set("open");
    openPage("connections");
  };
  return (
    <If
      when={snapshot().connections.length}
      else={<Label kind="detail">{isRunning() ? t("connections.noneOpen") : t("connections.needsKernel")}</Label>}
    >
      {/* What it lists must not hold it open, or it would not get lower with the window. */}
      <View class="min-h-49 grow" onLayout={(e) => height.set(e.bounds.size.height)}>
        <View class="absolute inset-x-0 top-0">
          <Each of={shown()} key={(c: Connection) => c.id}>
            {(c) => (
              <Tile
                accessibilityLabel={clauses([`${maker(c())} ${c().host}`, wayInWords(c()), bytes(moved(c()))])}
                class="min-h-7 justify-center"
                onPress={seeAll}
              >
                <View class="flex-row items-center gap-3">
                  <Baseline>
                    <Clipped class={isTight() ? "w-24" : "w-32"} text={maker(c()) || t("trafficView.unknown")} />
                    <Clipped kind="detail" class="min-w-0 flex-[4]" text={c().host} />
                    <If when={!isTight()}>
                      <Way of={c().chain[0] ?? ""} class="min-w-0 flex-[3]" />
                    </If>
                  </Baseline>
                  <If when={isTight()}>
                    <View class="p-1" tooltip={<Hint text={wayInWords(c())} />}>
                      <WayMark of={kindOfWay(c().chain[0] ?? "")} />
                    </View>
                  </If>
                  <Label kind="note" class="w-16 text-end tabular-nums">
                    {bytes(moved(c()))}
                  </Label>
                </View>
              </Tile>
            )}
          </Each>
        </View>
      </View>
    </If>
  );
}

const wayInWords = (c: Connection) => linesOf(nodeBehind(c.chain[0] ?? "")).title;

function Way(props: { of: string; class: string }) {
  return (
    <View class={`flex-row items-center gap-1.5 ${props.class}`}>
      <WayMark of={kindOfWay(props.of)} />
      <Clipped kind="note" class="min-w-0 flex-1" text={linesOf(nodeBehind(props.of)).title} />
    </View>
  );
}

/** The groups there is something to choose in, and what each leads to. */
export function GroupsCard() {
  const own = () => groups().filter((g) => !alikeGroups().includes(g));
  const delay = (g: Group) => delayOf(nodeBehind(g.now));
  const inWords = (g: Group) =>
    clauses([
      t("overview.seeGroup", { name: g.name }),
      linesOf(nodeBehind(g.now)).title,
      delay(g) == null ? "" : delayText(delay(g)!),
    ]);
  const see = (name: string) => {
    showGroup(name);
    openPage("nodes");
  };
  const left = () => own().length - LINES;
  return (
    <Panel
      icon="anchor"
      title={t("nodes.groups")}
      // Where the days follow, those take the room that is left.
      class={showsAll() ? "" : "min-h-52 grow gap-4"}
      end={
        <If when={groups().length}>
          <Button testID="see-groups" size="sm" label={t("overview.allGroups")} onPress={() => openPage("nodes")} />
        </If>
      }
    >
      <If when={groups().length} else={<Label kind="detail">{t("overview.needsKernel")}</Label>}>
        <View>
          <Each of={own().slice(0, LINES)} key={(g: Group) => g.name}>
            {(group) => (
              <Tile
                testID={`see-group-${group().name}`}
                accessibilityLabel={inWords(group())}
                class="min-h-7 justify-center"
                onPress={() => see(group().name)}
              >
                <View class="flex-row items-center">
                  <Baseline>
                    <Clipped class="min-w-0 flex-1" text={group().name} />
                    <Way of={group().now} class="min-w-0 flex-1" />
                    <Label
                      kind="note"
                      tone={delay(group()) === 0 ? "danger" : undefined}
                      class="w-16 text-end tabular-nums"
                    >
                      {delay(group()) == null ? "" : delayText(delay(group())!)}
                    </Label>
                  </Baseline>
                </View>
              </Tile>
            )}
          </Each>
        </View>
        <If when={left() > 0}>
          <Label kind="note">{t("overview.moreGroups", { count: left() })}</Label>
        </If>
        <If when={alikeGroups().length}>
          <View class="gap-1">
            <Label kind="note">{t("nodes.alike", { groups: counted("policyGroup", alikeGroups().length) })}</Label>
            <View class="flex-row flex-wrap gap-x-5">
              <Each of={alikeGroups()} key={(g: Group) => g.name}>
                {(group) => (
                  <Tile
                    testID={`see-group-${group().name}`}
                    accessibilityLabel={inWords(group())}
                    class="min-h-7 justify-center"
                    onPress={() => see(group().name)}
                  >
                    <Label kind="detail">{group().name}</Label>
                  </Tile>
                )}
              </Each>
            </View>
          </View>
        </If>
      </If>
    </Panel>
  );
}
