// The settings that open in place to be typed.
import { Clipboard, signal, View, type Accessor, type JSX, type Signal } from "nsh";
import { Settings as Native, type DelayTest, type KernelOptions } from "app-native";
import { remember } from "./drafts";
import { listed, t } from "./i18n";
import { message } from "./kernel";
import { terminalCommand } from "./menus";
import { ProblemOf, Setting } from "./SettingRow";
import { changing, setBypass, setDelayTest, setNames, setOptions, setPort, settings, type Subject } from "./settings";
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
const namesDraft = signal<Draft<string> | null>(null);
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
    const isSame = remember(() => draft()?.now);
    if (!current || !(await props.save(current.now))) return;
    // What was typed meanwhile is a change of what is in use by now.
    if (isSame()) await start();
    else props.draft.update((d) => d && { ...d, saved: current.now });
    isSaved.set(true);
    setTimeout(() => isSaved.set(false), 2000);
  };
  return (
    <Item>
      <Row title={props.title} detail={isChanged(draft()) ? t("settingsForms.unsaved") : props.detail}>
        <Button
          testID={`edit-${props.id}`}
          label={draft()?.open ? t("settingsForms.collapse") : t("common.edit")}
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
                <Button
                  testID={`reset-${props.id}`}
                  label={t("settingsForms.discard")}
                  disabled={changing()}
                  onPress={start}
                />
              </If>
              <Button
                testID={`save-${props.id}`}
                variant="primary"
                label={isSaved() ? t("settingsForms.saved") : t("common.save")}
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
    const isSame = remember(portDraft);
    if (isPortChanged() && (await setPort(Number(portDraft()))) && isSame()) portDraft.set(null);
  };
  return (
    <If when={settings().port}>
      {(port) => (
        <Setting of="port" title={t("settingsForms.port")} detail={t("settingsForms.portDetail", { port: port() })}>
          <TextField
            testID="port"
            class="w-24"
            accessibilityLabel={t("settingsForms.port")}
            value={portDraft() ?? String(port())}
            onChange={({ value }) => portDraft.set(value.replace(/\D/g, ""))}
            onSubmit={save}
          />
          <If when={isPortChanged()}>
            <Button testID="save-port" variant="primary" label={t("common.save")} busy={changing()} onPress={save} />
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
        <Row title={t("settingsForms.terminal")} detail={t("settingsForms.terminalDetail")}>
          <Button
            testID="copy-terminal"
            label={copied() ? t("common.copied") : t("settingsForms.copyCommand")}
            onPress={copy}
          />
        </Row>
      </Item>
    </If>
  );
}

export function Bypass() {
  const bypassed = () => {
    const all = settings().bypass;
    if (!all.length) return t("settingsForms.noExceptions");
    return t("settingsForms.except", {
      hosts: listed(all.slice(0, FEW)),
      more: all.length > FEW ? t("settingsForms.moreHosts", { count: all.length }) : "",
    });
  };
  return (
    <Form
      id="bypass"
      of="bypass"
      title={t("settingsForms.exceptions")}
      detail={bypassed()}
      draft={bypassDraft}
      load={async () => settings().bypass.join("\n")}
      save={(text) => setBypass(lines(text))}
    >
      {(text, set) => (
        <Lines
          id="bypass"
          title={t("settingsForms.exceptionsLabel")}
          detail={t("settingsForms.exceptionsDetail")}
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
      title={t("settingsForms.delayTest")}
      detail={t("settingsForms.delayTestDetail")}
      draft={delayTestDraft}
      load={() => Native.delayTest()}
      save={setDelayTest}
    >
      {(f, replace) => {
        const set = (part: Partial<DelayTest>) => replace({ ...f(), ...part });
        return (
          <View class="gap-4">
            <Field title={t("settingsForms.testUrl")} detail={t("settingsForms.testUrlDetail")}>
              <TextField
                testID="test-url"
                accessibilityLabel={t("settingsForms.testUrl")}
                value={f().url}
                onChange={({ value }) => set({ url: value })}
              />
            </Field>
            <Field title={t("settingsForms.interval")} detail={t("settingsForms.intervalDetail")}>
              <NumberField
                id="test-interval"
                label={t("settingsForms.intervalLabel")}
                value={f().interval}
                onChange={(interval) => set({ interval })}
              />
            </Field>
            <Field title={t("settingsForms.tolerance")} detail={t("settingsForms.toleranceDetail")}>
              <NumberField
                id="test-tolerance"
                label={t("settingsForms.toleranceLabel")}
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
      title={t("settingsForms.kernel")}
      detail={t("settingsForms.kernelDetail")}
      draft={kernelDraft}
      load={() => Native.options()}
      save={save}
    >
      {(f, replace) => {
        const set = (part: Partial<KernelOptions>) => replace({ ...f(), ...part });
        return (
          <View class="gap-4">
            <Field title={t("settingsForms.directDns")} detail={t("settingsForms.directDnsDetail")}>
              <TextField
                testID="direct-dns"
                accessibilityLabel={t("settingsForms.directDns")}
                value={f().directDns}
                onChange={(e) => set({ directDns: e.value })}
              />
            </Field>
            <If when={f().proxyDns != null}>
              <Field title={t("settingsForms.proxyDns")} detail={t("settingsForms.proxyDnsDetail")}>
                <TextField
                  testID="proxy-dns"
                  accessibilityLabel={t("settingsForms.proxyDns")}
                  value={f().proxyDns ?? ""}
                  onChange={(e) => set({ proxyDns: e.value })}
                />
              </Field>
            </If>
            <Lines
              id="real-ip"
              title={t("settingsForms.realIp")}
              detail={t("settingsForms.realIpDetail")}
              value={f().realIp.join("\n")}
              onChange={(v) => set({ realIp: v.split("\n") })}
            />
            <Row title={t("settingsForms.sniff")} detail={t("settingsForms.sniffDetail")}>
              <Switch
                testID="sniff"
                accessibilityLabel={t("settingsForms.sniff")}
                checked={f().sniff}
                onChange={({ checked }) => set({ sniff: checked })}
              />
            </Row>
            <If when={f().tunStack != null}>
              <View class="gap-4">
                <Field title={t("settingsForms.stack")} detail={t("settingsForms.stackDetail")}>
                  <Choices
                    accessibilityLabel={t("settingsForms.stack")}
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
                  title={t("settingsForms.excluded")}
                  detail={t("settingsForms.excludedDetail")}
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

/** Where the names of the user's own lead. */
export function NamesForm() {
  return (
    <Form
      id="names"
      of="names"
      title={t("settingsForms.names")}
      detail={t("settingsForms.namesDetail")}
      draft={namesDraft}
      load={Native.names}
      save={setNames}
    >
      {(now, set) => (
        <Lines
          id="names"
          title={t("settingsForms.namesLines")}
          detail={t("settingsForms.namesHow")}
          value={now()}
          onChange={set}
        />
      )}
    </Form>
  );
}
