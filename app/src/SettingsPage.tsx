import { Scroll, signal, Text, View, type JSX } from "nsh";
import { Combobox, Input } from "nsh/base";
import { Settings, type KernelOptions } from "app-native";
import { BackupRow } from "./BackupRow";
import { Action, Choice, FIELD, Row, Toggle } from "./controls";
import { proxyProblem } from "./kernel";
import {
  authorize,
  changing,
  openAtLogin,
  read,
  setAutoStart,
  setBypass,
  setFont,
  setOpenAtLogin,
  setOptions,
  setSystemProxy,
  setTraySpeed,
  setTun,
  settings,
  settingsProblem,
} from "./settings";
import { available, check, install, installed, updateNote, updating } from "./updates";

const STACKS = ["mixed", "system", "gvisor"];

export function SettingsPage() {
  void read().catch(() => {});
  return (
    <Scroll class="flex-1">
      <View class="gap-3 px-4 pb-4">
        <Each of={[settingsProblem(), proxyProblem()].filter((p) => p !== "")}>
          {(problem) => <Text class="text-sm text-destructive">{problem()}</Text>}
        </Each>

        <Section title="网络" />
        <Row title="TUN 模式" detail="接管整台电脑的流量，不用逐个设置软件的代理">
          <Switch id="tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
        </Row>
        <Row title="系统代理" detail="让遵循系统设置的软件走代理，不需要管理员权限。内核停止时自动关闭">
          <Switch id="system-proxy" label="系统代理" on={settings().systemProxy} onChange={setSystemProxy} />
        </Row>
        <Bypass />
        <KernelForm />

        <Section title="通用" />
        <Row title="登录时打开云帆" detail="登录电脑后自动打开，只显示托盘图标">
          <Switch id="open-at-login" label="登录时打开云帆" on={openAtLogin()} onChange={setOpenAtLogin} />
        </Row>
        <Row title="打开云帆时启动内核" detail="打开后直接开始代理">
          <Switch id="auto-start" label="打开云帆时启动内核" on={settings().autoStart} onChange={setAutoStart} />
        </Row>
        <Row title="托盘显示网速" detail="在菜单栏图标旁显示下载和上传速度">
          <Switch id="tray-speed" label="托盘显示网速" on={settings().traySpeed} onChange={setTraySpeed} />
        </Row>
        <Row title="字体" detail="云帆窗口使用的字体">
          <FontField />
        </Row>
        <BackupRow />

        <Section title="内核" />
        <Row title={`sing-box ${installed()}`} detail={updateNote() || (available() ? `可以更新到 ${available()}` : "每天自动检查更新")}>
          <If when={available() !== ""}>
            <Action
              testID="install-update"
              kind="primary"
              label={updating() === "install" ? "更新中…" : `更新到 ${available()}`}
              disabled={updating() !== ""}
              onPress={install}
            />
          </If>
          <If when={available() === ""}>
            <Action
              testID="check-update"
              label={updating() === "check" ? "检查中…" : "检查更新"}
              disabled={updating() !== ""}
              onPress={check}
            />
          </If>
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
        <Verse />
      </View>
    </Scroll>
  );
}

/** The poem the app is named after. */
function Verse() {
  return (
    <View class="flex-row items-baseline justify-center pt-2">
      <Text class="text-sm text-muted-foreground">长风破浪会有时，</Text>
      <Text class="text-sm font-medium text-foreground">直挂云帆济沧海。</Text>
      <Text class="pl-2 text-xs text-muted-foreground">李白《行路难》</Text>
    </View>
  );
}

/** The fonts of this Mac, found by typing. */
function FontField() {
  const families = signal<string[]>([]);
  Settings.fonts().then(families.set, () => {});
  const items = () => [{ value: "", title: "系统默认" }, ...families().map((f) => ({ value: f, title: f }))];
  return (
    <Combobox
      testID="font"
      inputTestID="font-search"
      accessibilityLabel="字体"
      items={items()}
      value={[settings().font]}
      onChange={({ value }) => void setFont(value[0] ?? "")}
      disabled={changing()}
      align="end"
      offset={4}
      class="w-56 flex-row items-center rounded-md border border-border px-3 py-1.5"
      inputClass="flex-1 text-sm text-foreground"
      popupClass="max-h-72 rounded-lg border border-border bg-background p-1 shadow-md"
      itemClass="group rounded-md px-2 py-1.5 focus:bg-secondary"
      triggerButton={<Text class="pl-1 text-sm text-muted-foreground">▾</Text>}
      empty={<Text class="p-3 text-center text-sm text-muted-foreground">没有这个字体</Text>}
      renderItem={(item) => (
        <View class="flex-row gap-3">
          <Text class="flex-1 text-sm text-foreground">{item.title}</Text>
          <Text class="text-sm text-foreground opacity-0 group-selected:opacity-100">✓</Text>
        </View>
      )}
    />
  );
}

function Section(props: { title: string }) {
  return <Text class="pt-2 text-sm font-medium text-muted-foreground">{props.title}</Text>;
}

function Switch(props: { id: string; label: string; on: boolean; onChange: (on: boolean) => void }) {
  return <Toggle {...props} disabled={changing()} />;
}

const lines = (text: string) => text.split("\n").map((l) => l.trim()).filter((l) => l !== "");

/** Values to edit, one to a line. */
function Lines(props: { id: string; title: string; detail: string; value: string; onChange: (value: string) => void }) {
  return (
    <Field title={props.title} detail={props.detail}>
      <Input
        testID={props.id}
        multiline
        class={`min-h-20 ${FIELD}`}
        value={props.value}
        onChange={(e) => props.onChange(e.value)}
      />
    </Field>
  );
}

function Field(props: { title: string; detail?: string; children?: JSX.Element }) {
  return (
    <View class="gap-1">
      <Text class="text-sm text-foreground">{props.title}</Text>
      <If when={!!props.detail}>
        <Text class="text-xs text-muted-foreground">{props.detail}</Text>
      </If>
      {props.children}
    </View>
  );
}

/** A form that opens in place. */
function Fold(props: { id: string; title: string; detail: string; onOpen: () => void; children?: JSX.Element }) {
  const open = signal(false);
  const flip = () => {
    if (!open()) props.onOpen();
    open.set(!open());
  };
  return (
    <View class="gap-3">
      <Row title={props.title} detail={props.detail}>
        <Action testID={props.id} label={open() ? "收起" : "修改"} onPress={flip} />
      </Row>
      <If when={open()}>{props.children}</If>
    </View>
  );
}

function Bypass() {
  const text = signal("");
  return (
    <Fold
      id="edit-bypass"
      title="系统代理的例外"
      detail={`${settings().bypass.length} 项不走系统代理`}
      onOpen={() => text.set(settings().bypass.join("\n"))}
    >
      <View class="gap-3 rounded-lg border border-border p-3">
        <Lines id="bypass" title="不走代理的地址" detail="每行一个，例如 *.local 或 10.0.0.0/8" value={text()} onChange={(v) => text.set(v)} />
        <View class="flex-row justify-end">
          <Action testID="save-bypass" kind="primary" label="保存" disabled={changing()} onPress={() => setBypass(lines(text()))} />
        </View>
      </View>
    </Fold>
  );
}

function KernelForm() {
  const form = signal<KernelOptions | null>(null);
  const problem = signal("");
  const load = () => {
    problem.set("");
    Settings.options().then(form.set, (e: unknown) => problem.set(e instanceof Error ? e.message : String(e)));
  };
  const set = (part: Partial<KernelOptions>) => form.set({ ...form()!, ...part });
  const save = async () => {
    const f = form()!;
    if (await setOptions({ ...f, realIp: lines(f.realIp.join("\n")), tunExclude: f.tunExclude && lines(f.tunExclude.join("\n")) })) load();
  };
  return (
    <Fold id="edit-kernel" title="DNS、嗅探和 TUN" detail="保存后内核会重新加载，现有连接会断开" onOpen={load}>
      <View class="gap-4 rounded-lg border border-border p-3">
        <If when={problem() !== ""}>
          <Text class="text-sm text-destructive">{problem()}</Text>
        </If>
        <If when={form() !== null}>
          <View class="gap-4">
            <Field title="直连 DNS" detail="解析直连网站和节点地址，例如 https://223.5.5.5/dns-query 或 223.5.5.5">
              <Input testID="direct-dns" class={FIELD} value={form()?.directDns ?? ""} onChange={(e) => set({ directDns: e.value })} />
            </Field>
            <If when={form()?.proxyDns != null}>
              <Field title="代理 DNS" detail="通过节点解析其他网站">
                <Input testID="proxy-dns" class={FIELD} value={form()?.proxyDns ?? ""} onChange={(e) => set({ proxyDns: e.value })} />
              </Field>
            </If>
            <Lines
              id="real-ip"
              title="不使用假 IP 的域名"
              detail="每行一个。+.lan 包括所有子域名，* 代表任意文字"
              value={form()?.realIp.join("\n") ?? ""}
              onChange={(v) => set({ realIp: v.split("\n") })}
            />
            <Row title="域名嗅探" detail="从连接内容中识别域名，让规则对直接访问 IP 的软件也有效">
              <Toggle id="sniff" label="域名嗅探" on={form()?.sniff ?? false} onChange={(on) => set({ sniff: on })} />
            </Row>
            <If when={form()?.tunStack != null}>
              <View class="gap-4">
                <Field title="TUN 协议栈" detail="mixed 兼顾速度和兼容性，遇到问题再换">
                  <View class="flex-row gap-1">
                    <Each of={STACKS}>
                      {(stack) => <Choice label={stack()} chosen={form()?.tunStack === stack()} onPress={() => set({ tunStack: stack() })} />}
                    </Each>
                  </View>
                </Field>
                <Field title="MTU">
                  <Input
                    testID="mtu"
                    class={`w-32 ${FIELD}`}
                    value={String(form()?.tunMtu ?? "")}
                    onChange={(e) => set({ tunMtu: Number(e.value.replace(/\D/g, "")) })}
                  />
                </Field>
                <Row title="严格路由" detail="防止流量绕过 TUN">
                  <Toggle id="strict-route" label="严格路由" on={form()?.tunStrictRoute ?? false} onChange={(on) => set({ tunStrictRoute: on })} />
                </Row>
                <Lines
                  id="tun-exclude"
                  title="不经过 TUN 的网段"
                  detail="每行一个，例如 100.64.0.0/10"
                  value={form()?.tunExclude?.join("\n") ?? ""}
                  onChange={(v) => set({ tunExclude: v.split("\n") })}
                />
              </View>
            </If>
            <View class="flex-row justify-end">
              <Action testID="save-kernel" kind="primary" label={changing() ? "保存中…" : "保存"} disabled={changing()} onPress={save} />
            </View>
          </View>
        </If>
      </View>
    </Fold>
  );
}
