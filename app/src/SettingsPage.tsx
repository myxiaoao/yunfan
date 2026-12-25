// The settings, in a few kinds.
import { resource, signal, View } from "nsh";
import { Settings } from "app-native";
import { AgentRow } from "./AgentRow";
import { BackupRow } from "./BackupRow";
import { ImportRow } from "./ImportRow";
import { LanGroup } from "./LanGroup";
import { NetworksGroup } from "./NetworksGroup";
import { PageBar } from "./PageBar";
import { PortsGroup } from "./PortsGroup";
import { ProblemOf, Setting, Switch } from "./SettingRow";
import { Bypass, DelayTestForm, KernelForm, PortRow } from "./SettingsForms";
import {
  APPEARANCES,
  authorize,
  changing,
  openAtLogin,
  setAppearance,
  setAutoStart,
  setAutoSwitch,
  setFont,
  setOpenAtLogin,
  setSystemProxy,
  setTraySpeed,
  setTun,
  settings,
  type Appearance,
} from "./settings";
import { Button } from "./ui/button";
import { Choices, Tabs } from "./ui/choice";
import { Label } from "./ui/label";
import { Page } from "./ui/layout";
import { Combobox } from "./ui/select";
import { Group, Item, Row } from "./ui/surface";
import { available, check, install, installed, isMissing, updateNote, updating } from "./updates";

type Section = "network" | "nodes" | "general" | "kernel";
const SECTIONS: { value: Section; label: string; testID: string }[] = [
  { value: "network", label: "网络", testID: "settings-network" },
  { value: "nodes", label: "节点", testID: "settings-nodes" },
  { value: "general", label: "通用", testID: "settings-general" },
  { value: "kernel", label: "内核", testID: "settings-kernel" },
];
/** Kept while other pages show. */
const section = signal<Section>("network");

export function SettingsPage() {
  return (
    <View class="flex-1">
      <PageBar narrow>
        <Tabs
          accessibilityLabel="设置分类"
          of={SECTIONS}
          value={section()}
          onChange={({ value }) => section.set(value)}
        />
      </PageBar>
      <Page narrow>
        <ProblemOf subject="page" />
        <If when={section() === "network"}>
          <Network />
        </If>
        <If when={section() === "nodes"}>
          <NodeSettings />
        </If>
        <If when={section() === "general"}>
          <General />
        </If>
        <If when={section() === "kernel"}>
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
        <Setting of="tun" title="TUN 模式" detail="接管整台电脑的流量，不用逐个设置软件的代理。">
          <Switch id="tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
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
      <PortsGroup />
      <LanGroup />
      <NetworksGroup />
      <Group>
        <KernelForm />
      </Group>
    </>
  );
}

function NodeSettings() {
  return (
    <Group>
      <Setting
        of="auto-switch"
        title="节点故障时自动切换"
        detail="正在用的节点没有响应时，改用自动选最快的策略组，恢复后再切回来。"
      >
        <Switch id="auto-switch" label="节点故障时自动切换" on={settings().autoSwitch} onChange={setAutoSwitch} />
      </Setting>
      <DelayTestForm />
    </Group>
  );
}

function General() {
  return (
    <>
      <Group>
        <Setting of="open-at-login" title="登录时打开云帆" detail="登录电脑后自动打开，只显示托盘图标。">
          <Switch id="open-at-login" label="登录时打开云帆" on={openAtLogin()} onChange={setOpenAtLogin} />
        </Setting>
        <Setting of="auto-start" title="打开云帆时启动内核" detail="打开后直接开始代理。">
          <Switch id="auto-start" label="打开云帆时启动内核" on={settings().autoStart} onChange={setAutoStart} />
        </Setting>
        <Setting of="tray-speed" title="托盘显示网速" detail="在菜单栏图标旁显示下载和上传速度。">
          <Switch id="tray-speed" label="托盘显示网速" on={settings().traySpeed} onChange={setTraySpeed} />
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
      <Verse />
    </>
  );
}

function KernelSettings() {
  const state = () => {
    if (isMissing()) return "代理由它完成，从它的 GitHub 发布页下载并校验。";
    return available() ? `可以更新到 ${available()}。` : "每天自动检查更新。";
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
            <Button testID="check-update" label="检查更新" busy={updating() !== ""} onPress={check} />
          </If>
        </Row>
      </Item>
      <Setting
        of="authorize"
        title="内核权限"
        detail={
          settings().authorized
            ? "已授权。更换内核文件后需要重新授权。"
            : "TUN 模式和按进程分流需要管理员权限。授权后，本机管理员账户下的任何程序都能以 root 身份运行这个内核。"
        }
      >
        <If when={settings().authorized}>
          <Label kind="detail">已授权</Label>
        </If>
        <If when={!settings().authorized}>
          <Button testID="authorize" label="授权…" disabled={changing() || isMissing()} onPress={authorize} />
        </If>
      </Setting>
    </Group>
  );
}

/** The poem the app is named after. */
function Verse() {
  return (
    <View class="flex-row items-baseline justify-center pt-2">
      <Label kind="detail">长风破浪会有时，</Label>
      <Label kind="heading">直挂云帆济沧海。</Label>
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
