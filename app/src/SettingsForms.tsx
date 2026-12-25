// The settings that open in place to be typed.
import { Clipboard, signal, View, type Accessor, type JSX, type Signal } from "nsh";
import { Settings as Native, type DelayTest, type KernelOptions } from "app-native";
import { message } from "./kernel";
import { terminalCommand } from "./menus";
import { ProblemOf, Setting } from "./SettingRow";
import { changing, setBypass, setDelayTest, setOptions, setPort, settings, type Subject } from "./settings";
import { Button } from "./ui/button";
import { Choices, Switch } from "./ui/choice";
import { Field, TextField } from "./ui/field";
import { Problem } from "./ui/layout";
import { glide } from "./ui/motion";
import { Item, Row } from "./ui/surface";

const STACKS = ["mixed", "system", "gvisor"].map((value) => ({ value, label: value }));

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
        accessibilityLabel={props.title}
        value={props.value}
        onChange={(e) => props.onChange(e.value)}
      />
    </Field>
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
      if (!draft()) glide();
      props.draft.set({ open: true, saved, now: saved });
    } catch (e) {
      loadProblem.set(message(e));
    }
  };
  const flip = () => {
    const current = draft();
    if (!current) return void start();
    glide();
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
    <Item>
      <Row title={props.title} detail={isChanged(draft()) ? "有未保存的修改" : props.detail}>
        <Button
          testID={`edit-${props.id}`}
          label={draft()?.open ? "收起" : "修改…"}
          expanded={!!draft()?.open}
          onPress={flip}
        />
      </Row>
      <Problem text={loadProblem()} />
      <If when={opened()}>
        {(shown) => (
          <View class="gap-4 pt-1">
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
                label={isSaved() ? "已保存" : "保存"}
                busy={changing()}
                onPress={save}
              />
            </View>
          </View>
        )}
      </If>
    </Item>
  );
}

/** What was typed as the port, until it is saved. */
const portDraft = signal<string | null>(null);

export function PortRow() {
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
          detail={`127.0.0.1:${port()}，支持 HTTP 和 SOCKS5。自己设置代理的软件填这个地址。`}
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

/** The first few say what kind of addresses these are. */
const FEW = 3;

/** Programs in a terminal go by what is set there, and not by the system. */
export function TerminalRow() {
  const copied = signal(false);
  const copy = async () => {
    await Clipboard.writeText(terminalCommand(settings().port ?? 0));
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  return (
    <If when={settings().port}>
      <Item>
        <Row title="终端" detail="终端里的命令不看系统代理。复制后在终端运行，只对那个窗口有效。">
          <Button testID="copy-terminal" label={copied() ? "已复制" : "复制代理命令"} onPress={copy} />
        </Row>
      </Item>
    </If>
  );
}

export function Bypass() {
  const bypassed = () => {
    const all = settings().bypass;
    if (!all.length) return "没有例外，都走系统代理。";
    return `${all.slice(0, FEW).join("、")}${all.length > FEW ? ` 等 ${all.length} 项` : ""}不走系统代理。`;
  };
  return (
    <Form
      id="bypass"
      of="bypass"
      title="例外"
      detail={bypassed()}
      draft={bypassDraft}
      load={async () => settings().bypass.join("\n")}
      save={(text) => setBypass(lines(text))}
    >
      {(text, set) => (
        <Lines
          id="bypass"
          title="不走代理的地址"
          detail="每行一个，例如 *.local 或 10.0.0.0/8。"
          value={text()}
          onChange={set}
        />
      )}
    </Form>
  );
}

export function DelayTestForm() {
  return (
    <Form
      id="delay-test"
      of="delay-test"
      title="测速"
      detail="使用的网址、自动测速的间隔和切换的容差。"
      draft={delayTestDraft}
      load={() => Native.delayTest()}
      save={setDelayTest}
    >
      {(f, replace) => {
        const set = (part: Partial<DelayTest>) => replace({ ...f(), ...part });
        return (
          <View class="gap-4">
            <Field title="测速网址" detail="手动测速和自动策略组都用它，最好选返回内容很少的网址。">
              <TextField
                testID="test-url"
                accessibilityLabel="测速网址"
                value={f().url}
                onChange={({ value }) => set({ url: value })}
              />
            </Field>
            <Field title="自动测速间隔（秒）" detail="30 到 1800。只影响自动选最快的策略组。">
              <NumberField
                id="test-interval"
                label="自动测速间隔"
                value={f().interval}
                onChange={(interval) => set({ interval })}
              />
            </Field>
            <Field title="切换容差（毫秒）" detail="其他节点至少快这么多时才切换，避免来回跳。">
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

export function KernelForm() {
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
      detail="还有 MTU、不使用假 IP 的域名和不经过 TUN 的网段。保存时连接会断开。"
      draft={kernelDraft}
      load={() => Native.options()}
      save={save}
    >
      {(f, replace) => {
        const set = (part: Partial<KernelOptions>) => replace({ ...f(), ...part });
        return (
          <View class="gap-4">
            <Field title="直连 DNS" detail="解析直连网站和节点地址，例如 https://223.5.5.5/dns-query 或 223.5.5.5。">
              <TextField
                testID="direct-dns"
                accessibilityLabel="直连 DNS"
                value={f().directDns}
                onChange={(e) => set({ directDns: e.value })}
              />
            </Field>
            <If when={f().proxyDns != null}>
              <Field title="代理 DNS" detail="通过节点解析其他网站。">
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
              detail="每行一个。+.lan 包括所有子域名，* 代表任意文字。"
              value={f().realIp.join("\n")}
              onChange={(v) => set({ realIp: v.split("\n") })}
            />
            <Row title="域名嗅探" detail="从连接内容中识别域名，让规则对直接访问 IP 的软件也有效。">
              <Switch
                testID="sniff"
                accessibilityLabel="域名嗅探"
                checked={f().sniff}
                onChange={({ checked }) => set({ sniff: checked })}
              />
            </Row>
            <If when={f().tunStack != null}>
              <View class="gap-4">
                <Field title="TUN 协议栈" detail="mixed 兼顾速度和兼容性，遇到问题再换。">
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
                <Lines
                  id="tun-exclude"
                  title="不经过 TUN 的网段"
                  detail="每行一个，例如 100.64.0.0/10。"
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
