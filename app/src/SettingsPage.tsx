// The settings, in a few kinds.
import { appInfo, openUrl, resource, View } from "nsh";
import { Settings } from "app-native";
import { AgentRow } from "./AgentRow";
import { BackupRow } from "./BackupRow";
import { ImportRow } from "./ImportRow";
import { groups, isRunning } from "./kernel";
import { LanGroup } from "./LanGroup";
import { reportIssue } from "./menus";
import { NetworksGroup } from "./NetworksGroup";
import { setSettingsSection, settingsSection, type SettingsSection } from "./navigation";
import { PageBar } from "./PageBar";
import { PortsGroup } from "./PortsGroup";
import { ProblemOf, Setting, Switch } from "./SettingRow";
import { Bypass, DelayTestForm, KernelForm, PortRow } from "./SettingsForms";
import {
  APPEARANCES,
  authorize,
  changing,
  openAtLogin,
  revoke,
  setAppearance,
  setAutoStart,
  setAutoSwitch,
  setBlockIpv6,
  setFont,
  setOpenAtLogin,
  setPublicDns,
  setSystemProxy,
  setTraySpeed,
  setTun,
  settings,
  type Appearance,
} from "./settings";
import { Button } from "./ui/button";
import { Choices, Tabs } from "./ui/choice";
import { confirm } from "./ui/dialog";
import { Label } from "./ui/label";
import { Page } from "./ui/layout";
import { Combobox } from "./ui/select";
import { Group, Item, Row } from "./ui/surface";
import { appRelease, available, check, install, installed, isMissing, updateNote, updating } from "./updates";

const SECTIONS: { value: SettingsSection; label: string; testID: string }[] = [
  { value: "network", label: "网络", testID: "settings-network" },
  { value: "sharing", label: "端口和共享", testID: "settings-sharing" },
  { value: "nodes", label: "节点", testID: "settings-nodes" },
  { value: "general", label: "通用", testID: "settings-general" },
  { value: "kernel", label: "内核", testID: "settings-kernel" },
];

export function SettingsPage() {
  return (
    <View class="flex-1">
      <PageBar narrow>
        <Tabs
          accessibilityLabel="设置分类"
          of={SECTIONS}
          value={settingsSection()}
          onChange={({ value }) => setSettingsSection(value)}
        />
      </PageBar>
      <Page narrow>
        <ProblemOf subject="page" />
        <If when={settingsSection() === "network"}>
          <Network />
        </If>
        <If when={settingsSection() === "sharing"}>
          <PortsGroup />
          <LanGroup />
        </If>
        <If when={settingsSection() === "nodes"}>
          <NodeSettings />
        </If>
        <If when={settingsSection() === "general"}>
          <General />
        </If>
        <If when={settingsSection() === "kernel"}>
          <KernelSettings />
        </If>
      </Page>
    </View>
  );
}

function Network() {
  return (
    <>
      <Group>
        <Setting
          of="tun"
          title="TUN 模式"
          detail="接管整台电脑的流量，不用逐个设置软件的代理。开关时现有连接会断开，第一次开启需要管理员密码。"
        >
          <Switch id="tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
        </Setting>
        <Setting
          of="block-ipv6"
          title="TUN 拦截 IPv6"
          detail="软件直接连接 IPv6 地址会绕过云帆，拦截后它们会改用 IPv4。需要直接访问 IPv6 网站时关闭。改动时现有连接会断开。"
        >
          <Switch id="block-ipv6" label="TUN 拦截 IPv6" on={settings().blockIpv6} onChange={setBlockIpv6} />
        </Setting>
        <Setting
          of="public-dns"
          title="TUN 使用公共 DNS"
          detail="系统 DNS 是路由器时，域名查询会绕过云帆。打开后，TUN 运行期间把系统 DNS 改为 223.5.5.5，停止后恢复。公司内网的域名可能会打不开。"
        >
          <Switch id="public-dns" label="TUN 使用公共 DNS" on={settings().publicDns} onChange={setPublicDns} />
        </Setting>
        <Setting
          of="system-proxy"
          title="系统代理"
          detail="让遵循系统设置的软件走代理，不需要管理员权限。内核停止时自动关闭。"
        >
          <Switch id="system-proxy" label="系统代理" on={settings().systemProxy} onChange={setSystemProxy} />
        </Setting>
        <PortRow />
        <Bypass />
      </Group>
      <Group>
        <KernelForm />
      </Group>
      <NetworksGroup />
    </>
  );
}

function NodeSettings() {
  /** Only a group that is a member of the one in use can take over. */
  const isWithout = () => {
    // The kernel leaves a dead node by itself in these, and in one that goes by speed nobody does.
    const automatic = new Set(groups().flatMap((g) => (g.selectable || g.bySpeed ? [] : [g.name])));
    return isRunning() && !groups().some((g) => g.selectable && g.members.some((m) => automatic.has(m.name)));
  };
  return (
    <Group>
      <Setting
        of="auto-switch"
        title="节点故障时自动切换"
        detail={
          isWithout()
            ? "现在不会切换：手动选择的策略组里，没有选择方式为“延迟最低”的策略组。先在“节点”页新建一个，再把它加进正在用的策略组。"
            : "正在用的节点没有响应时，改用同一策略组里“延迟最低”的策略组，恢复后再切回来。切换时连接会断开。"
        }
      >
        <Switch id="auto-switch" label="节点故障时自动切换" on={settings().autoSwitch} onChange={setAutoSwitch} />
      </Setting>
      <DelayTestForm />
    </Group>
  );
}

/** The app's own version. It cannot replace itself, so it says how that is done. */
function AboutRow() {
  const detail = () =>
    appRelease()
      ? `${appRelease()!.version} 已发布。用 Homebrew 安装的，在终端运行 brew upgrade --cask yunfan；手动安装的，下载后替换。`
      : "每天检查一次新版本。";
  return (
    <Item>
      <Row title={`云帆 ${appInfo().version ?? ""}`} subtitle={<Verse />} detail={detail()}>
        <If when={appRelease()}>
          {(release) => <Button testID="see-release" label="查看新版本" onPress={() => void openUrl(release().url)} />}
        </If>
        <Button testID="report-issue" label="报告问题…" onPress={reportIssue} />
      </Row>
    </Item>
  );
}

function General() {
  return (
    <>
      <Group>
        <AboutRow />
      </Group>
      <Group>
        <Setting
          of="open-at-login"
          title="登录时打开云帆"
          detail="登录电脑后自动打开，只显示菜单栏图标。要同时开始代理，再打开下面一项。"
        >
          <Switch id="open-at-login" label="登录时打开云帆" on={openAtLogin()} onChange={setOpenAtLogin} />
        </Setting>
        <Setting of="auto-start" title="打开云帆时启动内核" detail="打开后直接开始代理。">
          <Switch id="auto-start" label="打开云帆时启动内核" on={settings().autoStart} onChange={setAutoStart} />
        </Setting>
        <Setting of="tray-speed" title="菜单栏显示网速" detail="在菜单栏图标旁用两行小字显示上传和下载速度。">
          <Switch id="tray-speed" label="菜单栏显示网速" on={settings().traySpeed} onChange={setTraySpeed} />
        </Setting>
      </Group>
      <Group>
        <Setting of="appearance" title="外观" detail="跟随系统时，浅色和深色随系统自动切换。">
          <Choices
            accessibilityLabel="外观"
            of={APPEARANCES}
            value={settings().appearance as Appearance}
            onChange={({ value }) => void setAppearance(value)}
          />
        </Setting>
        <Setting of="font" title="字体" detail="云帆窗口使用的字体。">
          <FontField />
        </Setting>
      </Group>
      <Group>
        <AgentRow />
      </Group>
      <Group>
        <ImportRow />
        <BackupRow />
      </Group>
    </>
  );
}

function KernelSettings() {
  const state = () => {
    if (isMissing()) return "代理由它完成，从它的 GitHub 发布页下载并校验，约 30 MB。";
    if (!available()) return "每天自动检查更新。";
    const password = settings().authorized ? "，并需要再输入一次管理员密码" : "";
    return `可以更新到 ${available()}。更新时连接会断开几秒${password}。`;
  };
  return (
    <Group>
      <Item>
        <Row title={isMissing() ? "sing-box 未安装" : `sing-box ${installed()}`} detail={updateNote() || state()}>
          <If when={isMissing() || available() !== ""}>
            <Button
              testID="install-update"
              label={isMissing() ? "下载并安装" : `更新到 ${available()}`}
              busy={updating() !== ""}
              onPress={install}
            />
          </If>
          <If when={!isMissing() && available() === ""}>
            <Button testID="check-update" label="检查更新" busy={updating() !== ""} onPress={() => void check()} />
          </If>
        </Row>
      </Item>
      <Setting
        of="authorize"
        title="内核权限"
        detail={
          settings().authorized
            ? "已授权以 root 身份运行，关闭 TUN 也不会收回。在此期间，本机管理员账户下的任何程序都能以 root 身份运行这个内核。"
            : "TUN 模式和按软件分流需要管理员权限。授权后，本机管理员账户下的任何程序都能以 root 身份运行这个内核，可以随时撤销。"
        }
      >
        <If when={settings().authorized}>
          <Button testID="revoke" label="撤销授权…" disabled={changing()} onPress={() => void askToRevoke()} />
        </If>
        <If when={!settings().authorized}>
          <Button testID="authorize" label="授权…" disabled={changing() || isMissing()} onPress={authorize} />
        </If>
      </Setting>
    </Group>
  );
}

async function askToRevoke() {
  const goOn = await confirm({
    title: "撤销内核的 root 权限？",
    description: "TUN 模式会关闭，按软件的规则不再生效，现有连接会断开。接下来要输入管理员密码。",
    action: "撤销授权",
  });
  if (goOn) await revoke();
}

/** The poem the app is named after. */
function Verse() {
  return (
    <View class="flex-row items-baseline">
      <Label kind="detail">长风破浪会有时，</Label>
      {/* The system's font leaves no room after a comma at the end. */}
      <Label class="ps-1">直挂云帆济沧海。</Label>
      <Label kind="note" class="ps-2">
        李白《行路难》
      </Label>
    </View>
  );
}

/** The fonts of this Mac, found by typing. */
function FontField() {
  const families = resource(() => Settings.fonts());
  return (
    <Combobox
      testID="font"
      inputTestID="font-search"
      accessibilityLabel="字体"
      items={[{ value: "", title: "系统默认" }, ...(families() ?? []).map((f) => ({ value: f, title: f }))]}
      value={settings().font}
      onChange={({ value }) => void setFont(value)}
      disabled={changing()}
      empty="没有这个字体"
    />
  );
}
