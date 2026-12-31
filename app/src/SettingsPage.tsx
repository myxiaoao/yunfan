// The settings, in a few kinds.
import { appInfo, openUrl, resource, View } from "nsh";
import { Settings as Native } from "app-native";
import { AgentRow } from "./AgentRow";
import { BackupRow } from "./BackupRow";
import { versionText } from "./format";
import { t } from "./i18n";
import { ImportRow } from "./ImportRow";
import { groups, isRunning } from "./kernel";
import { LanGroup } from "./LanGroup";
import { reportIssue } from "./menus";
import { NetworksGroup } from "./NetworksGroup";
import {
  openSettings,
  setReportShown,
  setSettingsSearch,
  settingsSearch,
  settingsSection,
  type SettingsSection,
} from "./navigation";
import { PageBar } from "./PageBar";
import { PortsGroup } from "./PortsGroup";
import { GlobalKeys } from "./GlobalKeys";
import { ProblemOf, Setting, Settings, Switch } from "./SettingRow";
import { Bypass, DelayTestForm, KernelForm, NamesForm, PortRow, TerminalRow } from "./SettingsForms";
import {
  APPEARANCES,
  LANGUAGES,
  authorize,
  changing,
  openAtLogin,
  revoke,
  setAppearance,
  setAutoStart,
  setAutoSwitch,
  setBlockIpv6,
  setDelayConnects,
  setFont,
  setLanguage,
  setOpenAtLogin,
  setPublicDns,
  setSystemProxy,
  setTraySpeed,
  setTun,
  settings,
  type Appearance,
  type Language,
} from "./settings";
import { matches } from "./search";
import { PLACES, wordsOf, type Place } from "./setting-places";
import { TailscaleSettings } from "./TailscaleSettings";
import { Button, Tile } from "./ui/button";
import { Choices, Tabs } from "./ui/choice";
import { confirm } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Icon } from "./ui/icon";
import { Baseline, Label } from "./ui/label";
import { Empty, Page } from "./ui/layout";
import { Combobox } from "./ui/select";
import { Card, Item, Row } from "./ui/surface";
import { Verse } from "./Verse";
import { WebdavRow } from "./WebdavRow";
import {
  appNote,
  appRelease,
  available,
  check,
  checkApp,
  checkingApp,
  install,
  installed,
  isMissing,
  updateApp,
  updateNote,
  updating,
  updatingApp,
} from "./updates";

const SECTIONS: { value: SettingsSection; label: string; testID: string }[] = [
  {
    value: "network",
    get label() {
      return t("settingsPage.network");
    },
    testID: "settings-network",
  },
  {
    value: "tailscale",
    get label() {
      return t("tailscale.title");
    },
    testID: "settings-tailscale",
  },
  {
    value: "sharing",
    get label() {
      return t("settingsPage.sharing");
    },
    testID: "settings-sharing",
  },
  {
    value: "kernel",
    get label() {
      return t("settingsPage.kernel");
    },
    testID: "settings-kernel",
  },
  {
    value: "general",
    get label() {
      return t("settingsPage.general");
    },
    testID: "settings-general",
  },
  {
    value: "tools",
    get label() {
      return t("settingsPage.tools");
    },
    testID: "settings-tools",
  },
];

export function SettingsPage() {
  return (
    <View class="flex-1">
      <PageBar
        narrow
        title={t("page.settings")}
        below={
          <Tabs
            accessibilityLabel={t("settingsPage.sections")}
            of={SECTIONS}
            // What a search finds is of all of them.
            value={settingsSearch().trim() ? null : settingsSection()}
            onChange={({ value }) => value && openSettings(value)}
          />
        }
      >
        <View class="w-60 flex-row">
          <SearchField
            value={settingsSearch()}
            placeholder={t("settingsPage.search")}
            onChange={({ value }) => setSettingsSearch(value)}
          />
        </View>
      </PageBar>
      <Page narrow>
        <ProblemOf subject="page" />
        <If when={!settingsSearch().trim()} else={<Found />}>
          <If when={settingsSection() === "network"}>
            <Network />
          </If>
          <If when={settingsSection() === "tailscale"}>
            <TailscaleSettings />
          </If>
          <If when={settingsSection() === "sharing"}>
            <PortsGroup />
            <LanGroup />
          </If>
          <If when={settingsSection() === "kernel"}>
            <KernelSettings />
          </If>
          <If when={settingsSection() === "general"}>
            <General />
          </If>
          <If when={settingsSection() === "tools"}>
            <Tools />
          </If>
        </If>
      </Page>
    </View>
  );
}

/** The settings that have what is looked for, each a way to its place. */
function Found() {
  const found = () => PLACES.filter((p) => matches(wordsOf(p), settingsSearch()));
  const sectionOf = (place: Place) => SECTIONS.find((s) => s.value === place.section)?.label ?? "";
  return (
    <If
      when={found().length}
      else={
        <Empty
          text={t("settingsPage.noMatch", { text: settingsSearch().trim() })}
          onClear={() => setSettingsSearch("")}
        />
      }
    >
      <Card class="px-4 py-1.5">
        <Each of={found()} key={(p: Place) => p.name}>
          {(place) => (
            <Tile
              testID={`found-${place().name}`}
              accessibilityLabel={t("settingsPage.placeIn", { name: t(place().name), section: sectionOf(place()) })}
              class="min-h-8 flex-row items-center gap-3"
              onPress={() => openSettings(place().section, place().group)}
            >
              <Baseline>
                <Label class="flex-1">{t(place().name)}</Label>
                <Label kind="note">{`${sectionOf(place())} · ${t(place().group)}`}</Label>
              </Baseline>
              <Icon name="chevronRight" />
            </Tile>
          )}
        </Each>
      </Card>
    </If>
  );
}

function Network() {
  /** What the two below are for. */
  const waits = () => (settings().tun ? "" : t("settingsPage.needsTun"));
  return (
    <>
      <Settings title="settingsPage.wholeMac">
        <Setting
          of="tun"
          title={t("settingsPage.tun")}
          detail={t("settingsPage.tunDetail", { password: settings().authorized ? "" : t("settingsPage.tunPassword") })}
        >
          <Switch id="tun" label={t("settingsPage.tun")} on={settings().tun} onChange={setTun} />
        </Setting>
        <Setting
          of="block-ipv6"
          title={t("settingsPage.blockIpv6")}
          detail={t("settingsPage.blockIpv6Detail", { waits: waits() })}
        >
          <Switch
            id="block-ipv6"
            label={t("settingsPage.blockIpv6Label")}
            on={settings().blockIpv6}
            onChange={setBlockIpv6}
          />
        </Setting>
        <Setting
          of="public-dns"
          title={t("settingsPage.publicDns")}
          detail={t("settingsPage.publicDnsDetail", { waits: waits() })}
        >
          <Switch
            id="public-dns"
            label={t("settingsPage.publicDnsLabel")}
            on={settings().publicDns}
            onChange={setPublicDns}
          />
        </Setting>
      </Settings>
      <Settings title="settingsPage.followers">
        <Setting of="system-proxy" title={t("settingsPage.systemProxy")} detail={t("settingsPage.systemProxyDetail")}>
          <Switch
            id="system-proxy"
            label={t("settingsPage.systemProxy")}
            on={settings().systemProxy}
            onChange={setSystemProxy}
          />
        </Setting>
        <Bypass />
        <PortRow />
        <TerminalRow />
      </Settings>
      <NetworksGroup />
    </>
  );
}

function AutoSwitch() {
  /** Only a group that is a member of the one in use can take over. */
  const isWithout = () => {
    // The kernel leaves a dead node by itself in these, and in one that goes by speed nobody does.
    const automatic = new Set(groups().flatMap((g) => (g.selectable || g.bySpeed ? [] : [g.name])));
    return isRunning() && !groups().some((g) => g.selectable && g.members.some((m) => automatic.has(m.name)));
  };
  return (
    <Setting
      of="auto-switch"
      title={t("settingsPage.autoSwitch")}
      detail={isWithout() ? t("settingsPage.autoSwitchNone") : t("settingsPage.autoSwitchDetail")}
    >
      <Switch
        id="auto-switch"
        label={t("settingsPage.autoSwitch")}
        on={settings().autoSwitch}
        onChange={setAutoSwitch}
      />
    </Setting>
  );
}

/** A version of the app newer than this one. A row of its own, as four buttons leave no room for the rest. */
function NewVersion() {
  return (
    <If when={appRelease()}>
      {(release) => (
        <Item>
          <Row
            title={t("settingsPage.release", { version: versionText(release().version) })}
            detail={appNote() || t("settingsPage.releaseDetail")}
          >
            <Button
              testID="see-release"
              label={t("settingsPage.seeRelease")}
              onPress={() => void openUrl(release().url)}
            />
            <Button
              testID="update-app"
              variant="primary"
              label={t("settingsPage.updateApp")}
              busy={updatingApp()}
              onPress={() => void updateApp()}
            />
          </Row>
        </Item>
      )}
    </If>
  );
}

function AboutRow() {
  return (
    <Item>
      <Row
        title={t("settingsPage.version", { version: versionText(appInfo().version) })}
        subtitle={<Verse />}
        detail={appRelease() ? "" : appNote() || t("settingsPage.updatesDaily")}
      >
        <If when={!appRelease()}>
          <Button
            testID="check-app"
            label={t("settingsPage.checkUpdates")}
            busy={checkingApp()}
            onPress={() => void checkApp()}
          />
        </If>
      </Row>
    </Item>
  );
}

function ReportRow() {
  return (
    <Item>
      <Row title={t("settingsPage.feedback")}>
        <Button testID="diagnosis" label={t("menus.diagnosis")} onPress={() => setReportShown(true)} />
        <Button testID="report-issue" label={t("settingsPage.report")} onPress={reportIssue} />
      </Row>
    </Item>
  );
}

function General() {
  return (
    <>
      <Settings title="settingsPage.startup">
        <Setting of="open-at-login" title={t("settingsPage.openAtLogin")} detail={t("settingsPage.openAtLoginDetail")}>
          <Switch
            id="open-at-login"
            label={t("settingsPage.openAtLogin")}
            on={openAtLogin()}
            onChange={setOpenAtLogin}
          />
        </Setting>
        <Setting of="auto-start" title={t("settingsPage.autoStart")} detail={t("settingsPage.autoStartDetail")}>
          <Switch
            id="auto-start"
            label={t("settingsPage.autoStart")}
            on={settings().autoStart}
            onChange={setAutoStart}
          />
        </Setting>
      </Settings>
      <Settings title="settingsPage.display">
        <Setting of="appearance" title={t("settingsPage.appearance")}>
          <Choices
            accessibilityLabel={t("settingsPage.appearance")}
            of={APPEARANCES}
            value={settings().appearance as Appearance}
            onChange={({ value }) => void setAppearance(value)}
          />
        </Setting>
        <Setting of="language" title={t("settingsPage.language")}>
          <Choices
            accessibilityLabel={t("settingsPage.language")}
            of={LANGUAGES}
            value={settings().language as Language}
            onChange={({ value }) => void setLanguage(value)}
          />
        </Setting>
        <Setting of="font" title={t("settingsPage.font")}>
          <FontField />
        </Setting>
        <Setting of="tray-speed" title={t("settingsPage.traySpeed")}>
          <Switch
            id="tray-speed"
            label={t("settingsPage.traySpeed")}
            on={settings().traySpeed}
            onChange={setTraySpeed}
          />
        </Setting>
      </Settings>
      <GlobalKeys />
      <Settings title="settingsPage.about">
        <NewVersion />
        <AboutRow />
        <ReportRow />
      </Settings>
    </>
  );
}

function Tools() {
  return (
    <>
      <Settings title="settingsPage.aiTools">
        <AgentRow />
      </Settings>
      <Settings title="settingsPage.data">
        <ImportRow />
        <BackupRow />
        <WebdavRow />
      </Settings>
    </>
  );
}

function KernelSettings() {
  const state = () => {
    if (isMissing()) return t("settingsPage.kernelDetail");
    if (!available()) return t("settingsPage.updatesDaily");
    const password = settings().authorized ? t("settingsPage.updatePassword") : "";
    return t("settingsPage.updateDetail", { version: versionText(available()), password });
  };
  return (
    <>
      <Settings title="settingsPage.kernelGroup">
        <Item>
          <Row
            title={isMissing() ? t("settingsPage.notInstalled") : `sing-box ${versionText(installed())}`}
            detail={updateNote() || state()}
          >
            <If when={isMissing() || available() !== ""}>
              <Button
                testID="install-update"
                label={
                  isMissing()
                    ? t("settingsPage.install")
                    : t("settingsPage.updateTo", { version: versionText(available()) })
                }
                busy={updating() !== ""}
                onPress={install}
              />
            </If>
            <If when={!isMissing() && available() === ""}>
              <Button
                testID="check-update"
                label={t("settingsPage.checkUpdates")}
                busy={updating() !== ""}
                onPress={() => void check()}
              />
            </If>
          </Row>
        </Item>
        <Setting
          of="authorize"
          title={t("settingsPage.permission")}
          detail={settings().authorized ? t("settingsPage.permissionGiven") : t("settingsPage.permissionDetail")}
        >
          <If when={settings().authorized}>
            <Button
              testID="revoke"
              label={t("settingsPage.revoke")}
              disabled={changing()}
              onPress={() => void askToRevoke()}
            />
          </If>
          <If when={!settings().authorized}>
            <Button
              testID="authorize"
              label={t("settingsPage.authorize")}
              disabled={changing() || isMissing()}
              onPress={authorize}
            />
          </If>
        </Setting>
      </Settings>
      <Settings title="settingsPage.nodes">
        <AutoSwitch />
        <Setting of="delay-way" title={t("settingsPage.delayWay")} detail={t("settingsPage.delayWayDetail")}>
          <Choices
            accessibilityLabel={t("settingsPage.delayWay")}
            of={[
              { value: false, label: t("settingsPage.roundTrip"), testID: "delay-round-trip" },
              { value: true, label: t("settingsPage.withConnecting"), testID: "delay-connects" },
            ]}
            value={settings().delayConnects}
            onChange={({ value }) => void setDelayConnects(value)}
          />
        </Setting>
        <DelayTestForm />
      </Settings>
      <Settings title="settingsPage.advanced">
        <NamesForm />
        <KernelForm />
      </Settings>
    </>
  );
}

async function askToRevoke() {
  const goOn = await confirm({
    title: t("settingsPage.askRevoke"),
    description: t("settingsPage.askRevokeDetail"),
    action: t("settingsPage.revokeNow"),
  });
  if (goOn) await revoke();
}

/** The fonts of this Mac, found by typing. */
function FontField() {
  const families = resource(() => Native.fonts());
  return (
    <Combobox
      testID="font"
      inputTestID="font-search"
      accessibilityLabel={t("settingsPage.font")}
      items={[
        { value: "", title: t("settingsPage.systemFont") },
        ...(families() ?? []).map((f) => ({ value: f, title: f })),
      ]}
      value={settings().font}
      onChange={({ value }) => void setFont(value)}
      disabled={changing()}
      empty={t("settingsPage.noFont")}
    />
  );
}
