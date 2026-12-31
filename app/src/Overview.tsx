// The first page: a board of cards, each about one thing, that says at a look how it stands.
import { resource, View, windowSize } from "nsh";
import { Traffic } from "app-native";
import { feed, ROOM_FOR_FOUR, showsAll } from "./connection-view";
import { exitIp, exitPlace, isChecked } from "./exits";
import { delayText, versionText } from "./format";
import { currentNode, decidingGroup, kindOfWay, linesOf } from "./groups";
import { clauses, counted, t } from "./i18n";
import {
  isRunning,
  mode,
  modeLabel,
  MODES,
  proxyProblem,
  proxyTaken,
  restarting,
  snapshot,
  setMode,
  status,
  toggle,
} from "./kernel";
import { openPage, openSettings, setRulesView, type Page as PageName } from "./navigation";
import { checkNetwork } from "./network";
import { NextStep } from "./NextStep";
import { openChoice } from "./Nodes";
import {
  ConnectionsCard,
  FeedCard,
  GroupsCard,
  Programs,
  ProgramsCard,
  ServicesCard,
  SubscriptionCard,
  TodayCard,
  WeekCard,
} from "./OverviewCards";
import { PageBar } from "./PageBar";
import { SpeedCard } from "./SpeedCard";
import { attentionOn } from "./reminders";
import { isOff, isRest, openRules, rules } from "./rules";
import { keepLooking } from "./seen";
import { changing, setSystemProxy, setTun, settings } from "./settings";
import { statusNote, statusText, statusTone } from "./status";
import { step } from "./steps";
import { isLoaded, problem } from "./subscriptions";
import { Button } from "./ui/button";
import { Choices, Switch } from "./ui/choice";
import { Label } from "./ui/label";
import { Board, Page } from "./ui/layout";
import { Notice } from "./ui/notice";
import { Route, type RouteTone, type Stop } from "./ui/route";
import { Voyage } from "./ui/scene";
import { Card } from "./ui/surface";
import { appRelease, isMissing } from "./updates";
import { Verse } from "./Verse";

const REFRESH_MS = 5000;
const WEEK = 7;

export function Overview() {
  openRules();
  const today = resource(() => Traffic.summary(1));
  const showsWeek = () => showsAll() || feed() === "week";
  const week = resource(showsWeek, () => Traffic.summary(WEEK));
  keepLooking(() => {
    today.refetch();
    if (showsWeek()) week.refetch();
  }, REFRESH_MS);
  /** Before there is a kernel and a node, nothing else here would say anything. */
  const isNew = () => step() === "install" || step() === "subscribe";
  const isWide = () => windowSize().width >= ROOM_FOR_FOUR;
  return (
    <View class="flex-1">
      <PageBar title={t("page.overview")}>
        <If when={!isNew()}>
          <Button testID="check-network" label={t("sidebar.check")} disabled={!isRunning()} onPress={checkNetwork} />
        </If>
      </PageBar>
      <Page fill>
        <If when={!isNew()} else={<NextStep />}>
          <Unread />
          <Way />
          {/* Below, as what comes and goes over the switches would move them away under the pointer. */}
          <If when={step() === "take"}>
            <NextStep />
          </If>
          <Attention />
          <Board wide={isWide()}>
            <SpeedCard of="down" span={t("overview.today")} moved={today()?.download ?? 0} />
            <SpeedCard of="up" span={t("overview.today")} moved={today()?.upload ?? 0} />
            <TodayCard of={today() ?? null} />
            <SubscriptionCard today={today() ?? null} />
          </Board>
          {/* Without connections nothing there would fill the rest of the window. */}
          <View class={`gap-3 ${snapshot().connections.length ? "grow" : ""} ${isWide() ? "flex-row" : ""}`}>
            <View class={`min-w-0 gap-3 ${isWide() ? "flex-1" : ""}`}>
              <If when={showsAll()} else={<FeedCard today={today() ?? null} week={week()?.days ?? []} length={WEEK} />}>
                <ConnectionsCard />
                <ProgramsCard of={today() ?? null} />
              </If>
            </View>
            <View class={`min-w-0 gap-3 ${isWide() ? "flex-1" : ""}`}>
              <GroupsCard />
              <If when={showsAll()}>
                <WeekCard of={week()?.days ?? []} length={WEEK} />
              </If>
              <ServicesCard />
            </View>
          </View>
          <View class="gap-1">
            <Programs />
            <Verse small />
          </View>
        </If>
      </Page>
    </View>
  );
}

/** Says that what there is could not be read, which looks like nothing otherwise. */
function Unread() {
  return (
    <If when={isLoaded() ? "" : problem()}>
      {(text) => (
        <Notice tone="danger" text={text()}>
          <Button
            testID="open-backups"
            label={t("nodes.openBackups")}
            onPress={() => openSettings("tools", "settingsPage.data")}
          />
        </Notice>
      )}
    </If>
  );
}

/** What needs the user on other pages, with the way there. */
function Attention() {
  const seeRules = () => {
    setRulesView("sets");
    openPage("rules");
  };
  const about = (page: PageName, press: () => void) => (
    <If when={attentionOn(page)}>
      {(text) => (
        <Notice text={text()}>
          <Button testID={`see-${page}`} label={t("overview.see")} onPress={press} />
        </Notice>
      )}
    </If>
  );
  return (
    <>
      {about("subscriptions", () => openPage("subscriptions"))}
      {about("rules", seeRules)}
      <If when={appRelease()}>
        {(release) => (
          <Notice text={t("settingsPage.release", { version: versionText(release().version) })}>
            <Button
              testID="see-update"
              label={t("overview.see")}
              onPress={() => openSettings("general", "settingsPage.about")}
            />
          </Notice>
        )}
      </If>
    </>
  );
}

/** What stands for what is not known, or not there. */
const NONE = "–";

/** Which way most of the traffic takes, from here to where it comes out. */
function Way() {
  const node = () => (isRunning() ? currentNode() : null);
  const name = () => node()?.name ?? "";
  const kind = () => (node() ? kindOfWay(name()) : null);
  const title = () => (node() ? linesOf(name()).title : NONE);
  const isFine = () => statusTone() === "success" && !!node();
  const inUse = () => rules().filter((r) => !isRest(r) && !isOff(r)).length;
  const tone = (): RouteTone => {
    const now = statusTone();
    if (now === "warning" || now === "danger") return now;
    if (!node()) return "off";
    return kind() === "direct" ? "direct" : now === "success" ? "node" : "off";
  };
  const detail = () => {
    if (statusNote() || !isRunning()) return statusNote();
    if (mode() === "direct") return t("overview.direct");
    return mode() === "rule" && inUse()
      ? t("overview.byRules", { rules: counted("rule", inUse()) })
      : t("overview.all");
  };
  const takers = () => clauses([settings().tun ? t("sidebar.tun") : "", isProxySet() ? t("sidebar.systemProxy") : ""]);
  /** Another program can have taken it. */
  const isProxySet = () => settings().systemProxy && !proxyTaken() && !proxyProblem();
  /** What goes through no node comes out of this network. */
  const exit = () => {
    if (!node() || kind() === "blocked") return { name: NONE };
    if (kind() !== "node") return { name: t("overview.ownNetwork") };
    return exitPlace(name())
      ? { name: exitPlace(name()), detail: exitIp(name()) }
      : { name: t(isChecked(name()) ? "overview.exitSilent" : "overview.exitUnknown") };
  };
  /** The other modes leave the rules out. */
  const howMany = () => (mode() === "rule" && inUse() ? counted("rule", inUse()) : "");
  const about = () =>
    clauses([node()?.delay == null ? "" : delayText(node()!.delay!), kind() === "node" ? linesOf(name()).source : ""]);
  const stops = (): Stop[] => [
    {
      icon: "laptop",
      kind: t("overview.from"),
      name: t("overview.thisMac"),
      detail: takers() || (settings().port ? t("overview.onlyPort", { port: settings().port! }) : ""),
    },
    {
      icon: "route",
      kind: t("overview.choice"),
      name: isRunning() ? modeLabel() : NONE,
      detail: howMany(),
      testID: "way-rules",
      accessibilityLabel: clauses([isRunning() ? modeLabel() : "", howMany(), t("overview.seeRules")]),
      onPress: () => openPage("rules"),
    },
    {
      icon: "anchor",
      kind: decidingGroup()?.name ?? t("overview.node"),
      name: title(),
      detail: about(),
      testID: "way-node",
      accessibilityLabel: clauses([t("sidebar.switchNode", { node: title() }), about()]),
      onPress: node() ? openChoice : undefined,
    },
    { icon: "globe", kind: t("overview.exit"), ...exit() },
  ];
  return (
    <Card>
      <Voyage
        testID="headline"
        title={isFine() ? t("overview.through", { node: title() }) : statusText()}
        detail={detail()}
        sailing={statusTone() === "success"}
      >
        <If when={status().kind === "stopped" && !restarting()}>
          <Button testID="start" variant="light" label={t("common.start")} onPress={toggle} />
        </If>
      </Voyage>
      <View class="gap-4 px-4 pt-2 pb-4">
        <Route testID="way" of={stops()} tone={tone()} />
        <Controls />
      </View>
    </Card>
  );
}

/** What changes the way: what brings the traffic of other programs here, and how it is divided. What each costs is
 * said in the settings. */
function Controls() {
  return (
    <View class="flex-row flex-wrap items-center gap-x-5 gap-y-2">
      <Taker
        id="side-system-proxy"
        label={t("sidebar.systemProxy")}
        on={settings().systemProxy}
        onChange={setSystemProxy}
      />
      <Taker id="side-tun" label={t("sidebar.tun")} on={settings().tun} onChange={setTun} />
      <View class="flex-1" />
      <Choices
        accessibilityLabel={t("sidebar.mode")}
        of={MODES.map((m) => ({ value: m.mode, label: m.label, testID: `mode-${m.mode}` }))}
        // Only a kernel that runs knows its mode.
        value={isRunning() ? mode() : ""}
        disabled={!isRunning()}
        onChange={({ value }) => void setMode(value)}
      />
    </View>
  );
}

function Taker(props: { id: string; label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <View class="flex-row items-center gap-2">
      <Switch
        testID={props.id}
        accessibilityLabel={props.label}
        checked={props.on}
        disabled={changing() || isMissing()}
        onChange={({ checked }) => props.onChange(checked)}
      />
      <Label>{props.label}</Label>
    </View>
  );
}
