import { Scroll, Text, View, type JSX } from "nsh";
import { Switch } from "nsh/base";
import { Action } from "./controls";
import {
  authorize,
  changing,
  openAtLogin,
  read,
  setAutoStart,
  setOpenAtLogin,
  setTun,
  settings,
  settingsProblem,
} from "./settings";

export function SettingsPage() {
  void read().catch(() => {});
  return (
    <Scroll class="flex-1">
      <View class="gap-3 px-4 pb-4">
        <If when={settingsProblem() !== ""}>
          <Text class="text-sm text-destructive">{settingsProblem()}</Text>
        </If>
        <Row title="TUN 模式" detail="接管整台电脑的流量，不用逐个设置软件的代理">
          <Toggle id="tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
        </Row>
        <Row title="登录时打开云帆" detail="登录电脑后自动打开，只显示托盘图标">
          <Toggle id="open-at-login" label="登录时打开云帆" on={openAtLogin()} onChange={setOpenAtLogin} />
        </Row>
        <Row title="打开云帆时启动内核" detail="打开后直接开始代理">
          <Toggle id="auto-start" label="打开云帆时启动内核" on={settings().autoStart} onChange={setAutoStart} />
        </Row>
        <Row
          title="内核权限"
          detail={
            settings().authorized
              ? "已授权。更换内核文件后需要重新授权"
              : "TUN 模式和按进程分流需要管理员权限。授权后，本机管理员账户下的任何程序都能以 root 身份运行这个内核"
          }
        >
          <If when={settings().authorized}>
            <Text class="text-sm text-muted-foreground">已授权</Text>
          </If>
          <If when={!settings().authorized}>
            <Action testID="authorize" label="授权" disabled={changing()} onPress={authorize} />
          </If>
        </Row>
      </View>
    </Scroll>
  );
}

function Row(props: { title: string; detail: string; children?: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-4 rounded-lg border border-border p-3">
      <View class="flex-1 gap-1">
        <Text class="font-medium text-foreground">{props.title}</Text>
        <Text class="text-sm text-muted-foreground">{props.detail}</Text>
      </View>
      {props.children}
    </View>
  );
}

function Toggle(props: { id: string; label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <Switch
      testID={props.id}
      accessibilityLabel={props.label}
      checked={props.on}
      disabled={changing()}
      onChange={({ checked }) => props.onChange(checked)}
      trackClass="w-9 rounded-full bg-muted p-0.5 transition-colors checked:bg-primary"
      thumbClass="size-4 rounded-full bg-background shadow-sm transition-transform checked:translate-x-4"
    />
  );
}
