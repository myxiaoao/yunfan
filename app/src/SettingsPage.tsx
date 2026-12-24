import { resource, signal, Text, View, type Accessor, type JSX, type Signal } from "nsh";
import { Settings, type DelayTest, type KernelOptions } from "app-native";
import { BackupRow } from "./BackupRow";
import { message, proxyProblem } from "./kernel";
import {
  authorize,
  changing,
  openAtLogin,
  setAppearance,
  setAutoStart,
  setBypass,
  setDelayTest,
  setFont,
  setOpenAtLogin,
  setOptions,
  setPort,
  setSystemProxy,
  setTraySpeed,
  setTun,
  settings,
  settingsProblem,
  type Appearance,
  type Subject,
} from "./settings";
import { Button } from "./ui/button";
import { Choices, Switch as BaseSwitch } from "./ui/choice";
import { Combobox, Field, TextField } from "./ui/field";
import { Heading, Page, Problem, Row } from "./ui/layout";
import { available, check, install, installed, updateNote, updating } from "./updates";

const APPEARANCES: { value: Appearance; label: string; testID: string }[] = [
  { value: "system", label: "跟随系统", testID: "appearance-system" },
  { value: "light", label: "浅色", testID: "appearance-light" },
  { value: "dark", label: "深色", testID: "appearance-dark" },
];
const STACKS = ["mixed", "system", "gvisor"].map((value) => ({ value, label: value }));

export function SettingsPage() {
  return (
    <Page>
      <ProblemOf subject="page" />
      <Heading title="网络" />
      <Setting of="tun" title="TUN 模式" detail="接管整台电脑的流量，不用逐个设置软件的代理">
        <Switch id="tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
      </Setting>
      <Setting
        of="system-proxy"
        title="系统代理"
        detail="让遵循系统设置的软件走代理，不需要管理员权限。内核停止时自动关闭"
      >
        <Switch id="system-proxy" label="系统代理" on={settings().systemProxy} onChange={setSystemProxy} />
      </Setting>
      <PortRow />
      <Bypass />
      <KernelForm />
      <DelayTestForm />

      <Heading title="通用" />
      <Setting of="open-at-login" title="登录时打开云帆" detail="登录电脑后自动打开，只显示托盘图标">
        <Switch id="open-at-login" label="登录时打开云帆" on={openAtLogin()} onChange={setOpenAtLogin} />
      </Setting>
      <Setting of="auto-start" title="打开云帆时启动内核" detail="打开后直接开始代理">
        <Switch id="auto-start" label="打开云帆时启动内核" on={settings().autoStart} onChange={setAutoStart} />
      </Setting>
      <Setting of="tray-speed" title="托盘显示网速" detail="在菜单栏图标旁显示下载和上传速度">
        <Switch id="tray-speed" label="托盘显示网速" on={settings().traySpeed} onChange={setTraySpeed} />
      </Setting>
      <Setting of="appearance" title="外观" detail="跟随系统时，浅色和深色随系统自动切换">
        <Choices
          accessibilityLabel="外观"
          of={APPEARANCES}
          value={settings().appearance as Appearance}
          onChange={({ value }) => void setAppearance(value)}
        />
      </Setting>
      <Setting of="font" title="字体" detail="云帆窗口使用的字体">
        <FontField />
      </Setting>
      <BackupRow />

      <Heading title="内核" />
      <Row
        title={`sing-box ${installed()}`}
        detail={updateNote() || (available() ? `可以更新到 ${available()}` : "每天自动检查更新")}
      >
        <If when={available() !== ""}>
          <Button
            testID="install-update"
            variant="primary"
            label={updating() === "install" ? "更新中…" : `更新到 ${available()}`}
            busy={updating() !== ""}
            onPress={install}
          />
        </If>
        <If when={available() === ""}>
          <Button
            testID="check-update"
            label={updating() === "check" ? "检查中…" : "检查更新"}
            busy={updating() !== ""}
            onPress={check}
          />
        </If>
      </Row>
      <Setting
        of="authorize"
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
          <Button testID="authorize" label="授权" disabled={changing()} onPress={authorize} />
        </If>
      </Setting>
      <Verse />
    </Page>
  );
}

/** A setting, and below it why changing it failed. */
function Setting(props: { of: Subject; title: string; detail: string; children?: JSX.Element }) {
  return (
    <View class="gap-1">
      <Row title={props.title} detail={props.detail}>
        {props.children}
      </Row>
      <ProblemOf subject={props.of} />
    </View>
  );
}

function ProblemOf(props: { subject: Subject }) {
  const text = () => {
    const problem = settingsProblem();
    if (problem?.of === props.subject) return problem.text;
    return props.subject === "system-proxy" ? proxyProblem() : "";
  };
  return (
    <If when={text()}>
      <View class="px-3">
        <Problem text={text()} />
      </View>
    </If>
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

function Switch(props: { id: string; label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <BaseSwitch
      testID={props.id}
      accessibilityLabel={props.label}
      checked={props.on}
      disabled={changing()}
      onChange={({ checked }) => props.onChange(checked)}
    />
  );
}

/** What was typed as the port, until it is saved. */
const portDraft = signal<string | null>(null);

function PortRow() {
  const isPortChanged = () => portDraft() != null && portDraft() !== String(settings().port);
  const save = async () => {
    if (isPortChanged() && (await setPort(Number(portDraft())))) portDraft.set(null);
  };
  return (
    <If when={settings().port}>
      {(port) => (
        <Setting
          of="port"
          title="代理端口"
          detail={`系统代理，以及自己设置代理的软件，使用 127.0.0.1:${port()}（HTTP 和 SOCKS5）`}
        >
          <TextField
            testID="port"
            class="w-24"
            accessibilityLabel="代理端口"
            value={portDraft() ?? String(port())}
            onChange={({ value }) => portDraft.set(value.replace(/\D/g, ""))}
            onSubmit={save}
          />
          <If when={isPortChanged()}>
            <Button testID="save-port" variant="primary" label="保存" busy={changing()} onPress={save} />
          </If>
        </Setting>
      )}
    </If>
  );
}

const lines = (text: string) =>
  text
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l !== "");

/** Values to edit, one to a line. */
function Lines(props: { id: string; title: string; detail: string; value: string; onChange: (value: string) => void }) {
  return (
    <Field title={props.title} detail={props.detail}>
      <TextField
        testID={props.id}
        multiline
        class="min-h-20"
        accessibilityLabel={props.title}
        value={props.value}
        onChange={(e) => props.onChange(e.value)}
      />
    </Field>
  );
}

interface Draft<T> {
  open: boolean;
  /** As it is in use. */
  saved: T;
  now: T;
}

const bypassDraft = signal<Draft<string> | null>(null);
const delayTestDraft = signal<Draft<DelayTest> | null>(null);
const kernelDraft = signal<Draft<KernelOptions> | null>(null);

const isChanged = (draft: Draft<unknown> | null) =>
  !!draft && JSON.stringify(draft.now) !== JSON.stringify(draft.saved);

/** A form that opens in place. What was typed stays until it is saved or given up, also while other
 * pages show. */
function Form<T>(props: {
  id: string;
  of: Subject;
  title: string;
  detail: string;
  draft: Signal<Draft<T> | null>;
  /** Reads what is in use. */
  load: () => Promise<T>;
  /** Whether it was saved. */
  save: (now: T) => Promise<boolean>;
  children: (now: Accessor<T>, set: (next: T) => void) => JSX.Element;
}) {
  const draft = () => props.draft();
  const opened = () => (draft()?.open ? draft() : null);
  const isSaved = signal(false);
  const loadProblem = signal("");
  const start = async () => {
    loadProblem.set("");
    try {
      const saved = await props.load();
      props.draft.set({ open: true, saved, now: saved });
    } catch (e) {
      loadProblem.set(message(e));
    }
  };
  const flip = () => {
    const current = draft();
    if (!current) return void start();
    // Closing a form with nothing to keep lets the next opening read again.
    props.draft.set(current.open && !isChanged(current) ? null : { ...current, open: !current.open });
  };
  const save = async () => {
    const current = draft();
    if (!current || !(await props.save(current.now))) return;
    await start();
    isSaved.set(true);
    setTimeout(() => isSaved.set(false), 2000);
  };
  return (
    <View class="gap-3">
      <Row title={props.title} detail={isChanged(draft()) ? "有未保存的修改" : props.detail}>
        <Button
          testID={`edit-${props.id}`}
          label={draft()?.open ? "收起" : "修改"}
          expanded={!!draft()?.open}
          onPress={flip}
        />
      </Row>
      <Problem text={loadProblem()} />
      <If when={opened()}>
        {(shown) => (
          <View class="gap-4 rounded-lg border border-border p-3">
            {props.children(
              () => shown().now,
              (now) => props.draft.update((d) => d && { ...d, now }),
            )}
            <View class="flex-row items-center justify-end gap-2">
              <View class="flex-1">
                <ProblemOf subject={props.of} />
              </View>
              <If when={isChanged(draft())}>
                <Button testID={`reset-${props.id}`} label="放弃修改" disabled={changing()} onPress={start} />
              </If>
              <Button
                testID={`save-${props.id}`}
                variant="primary"
                label={changing() ? "保存中…" : isSaved() ? "已保存" : "保存"}
                busy={changing()}
                onPress={save}
              />
            </View>
          </View>
        )}
      </If>
    </View>
  );
}

function Bypass() {
  return (
    <Form
      id="bypass"
      of="bypass"
      title="系统代理的例外"
      detail={`${settings().bypass.length} 项不走系统代理`}
      draft={bypassDraft}
      load={async () => settings().bypass.join("\n")}
      save={(text) => setBypass(lines(text))}
    >
      {(text, set) => (
        <Lines
          id="bypass"
          title="不走代理的地址"
          detail="每行一个，例如 *.local 或 10.0.0.0/8"
          value={text()}
          onChange={set}
        />
      )}
    </Form>
  );
}

function KernelForm() {
  const save = (f: KernelOptions) =>
    setOptions({
      ...f,
      realIp: lines(f.realIp.join("\n")),
      tunExclude: f.tunExclude && lines(f.tunExclude.join("\n")),
    });
  return (
    <Form
      id="kernel"
      of="kernel"
      title="DNS、嗅探和 TUN"
      detail="保存后内核会重新加载，现有连接会断开"
      draft={kernelDraft}
      load={() => Settings.options()}
      save={save}
    >
      {(f, replace) => {
        const set = (part: Partial<KernelOptions>) => replace({ ...f(), ...part });
        return (
          <View class="gap-4">
            <Field title="直连 DNS" detail="解析直连网站和节点地址，例如 https://223.5.5.5/dns-query 或 223.5.5.5">
              <TextField
                testID="direct-dns"
                accessibilityLabel="直连 DNS"
                value={f().directDns}
                onChange={(e) => set({ directDns: e.value })}
              />
            </Field>
            <If when={f().proxyDns != null}>
              <Field title="代理 DNS" detail="通过节点解析其他网站">
                <TextField
                  testID="proxy-dns"
                  accessibilityLabel="代理 DNS"
                  value={f().proxyDns ?? ""}
                  onChange={(e) => set({ proxyDns: e.value })}
                />
              </Field>
            </If>
            <Lines
              id="real-ip"
              title="不使用假 IP 的域名"
              detail="每行一个。+.lan 包括所有子域名，* 代表任意文字"
              value={f().realIp.join("\n")}
              onChange={(v) => set({ realIp: v.split("\n") })}
            />
            <Row title="域名嗅探" detail="从连接内容中识别域名，让规则对直接访问 IP 的软件也有效">
              <BaseSwitch
                testID="sniff"
                accessibilityLabel="域名嗅探"
                checked={f().sniff}
                onChange={({ checked }) => set({ sniff: checked })}
              />
            </Row>
            <If when={f().tunStack != null}>
              <View class="gap-4">
                <Field title="TUN 协议栈" detail="mixed 兼顾速度和兼容性，遇到问题再换">
                  <Choices
                    accessibilityLabel="TUN 协议栈"
                    of={STACKS}
                    value={f().tunStack}
                    onChange={({ value }) => set({ tunStack: value })}
                  />
                </Field>
                <Field title="MTU">
                  <NumberField id="mtu" label="MTU" value={f().tunMtu ?? 0} onChange={(tunMtu) => set({ tunMtu })} />
                </Field>
                <Row title="严格路由" detail="防止流量绕过 TUN">
                  <BaseSwitch
                    testID="strict-route"
                    accessibilityLabel="严格路由"
                    checked={f().tunStrictRoute ?? false}
                    onChange={({ checked }) => set({ tunStrictRoute: checked })}
                  />
                </Row>
                <Lines
                  id="tun-exclude"
                  title="不经过 TUN 的网段"
                  detail="每行一个，例如 100.64.0.0/10"
                  value={f().tunExclude?.join("\n") ?? ""}
                  onChange={(v) => set({ tunExclude: v.split("\n") })}
                />
              </View>
            </If>
          </View>
        );
      }}
    </Form>
  );
}

/** A whole number to edit. */
function NumberField(props: { id: string; label: string; value: number; onChange: (value: number) => void }) {
  return (
    <TextField
      testID={props.id}
      class="w-32"
      accessibilityLabel={props.label}
      value={String(props.value)}
      onChange={({ value }) => props.onChange(Number(value.replace(/\D/g, "")))}
    />
  );
}

function DelayTestForm() {
  return (
    <Form
      id="delay-test"
      of="delay-test"
      title="测速"
      detail="测速使用的网址，以及自动策略组多久测一次"
      draft={delayTestDraft}
      load={() => Settings.delayTest()}
      save={setDelayTest}
    >
      {(f, replace) => {
        const set = (part: Partial<DelayTest>) => replace({ ...f(), ...part });
        return (
          <View class="gap-4">
            <Field title="测速网址" detail="手动测速和自动策略组都用它，最好选返回内容很少的网址">
              <TextField
                testID="test-url"
                accessibilityLabel="测速网址"
                value={f().url}
                onChange={({ value }) => set({ url: value })}
              />
            </Field>
            <Field title="自动测速间隔（秒）" detail="30 到 1800。只影响自动选最快的策略组">
              <NumberField
                id="test-interval"
                label="自动测速间隔"
                value={f().interval}
                onChange={(interval) => set({ interval })}
              />
            </Field>
            <Field title="切换容差（毫秒）" detail="其他节点至少快这么多时才切换，避免来回跳">
              <NumberField
                id="test-tolerance"
                label="切换容差"
                value={f().tolerance}
                onChange={(tolerance) => set({ tolerance })}
              />
            </Field>
          </View>
        );
      }}
    </Form>
  );
}
