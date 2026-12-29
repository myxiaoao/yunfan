// The settings of the ports with a way of their own.
import { Clipboard, signal, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { Ports, type Port, type PortRule } from "app-native";
import { clauses, counted, listed, t } from "./i18n";
import { message } from "./kernel";
import { terminalCommand } from "./menus";
import {
  addPortRule,
  changePort,
  changePortRule,
  closePort,
  editPort,
  leavePort,
  loadPorts,
  newPort,
  NO_DRAFT,
  portDraft,
  ports,
  portTargets,
  removePort,
  removePortRule,
  savePort,
} from "./ports";
import { ProblemOf, Settings } from "./SettingRow";
import { ConditionFields, isAboutProgram } from "./RulePanels";
import { RightsNotice } from "./RulesTabs";
import { targetName } from "./rules";
import { keepLooking } from "./seen";
import { changing, reportProblem } from "./settings";
import { Button, Disclosure, IconButton } from "./ui/button";
import { confirm } from "./ui/dialog";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Combobox } from "./ui/select";
import { Item, Row } from "./ui/surface";

const REFRESH_MS = 5000;

export function PortsGroup() {
  void loadPorts().catch((e) => reportProblem("ports", message(e)));
  // One that another program had is open again without anybody's doing.
  keepLooking(() => {
    if (ports().some((p) => p.taken)) void loadPorts().catch(() => {});
  }, REFRESH_MS);
  const isAdding = () => portDraft()?.old === null;
  const isShown = signal(false);
  const showExtension = async () => {
    try {
      await Ports.showExtension();
      glide();
      isShown.set(true);
    } catch (e) {
      reportProblem("ports", message(e));
    }
  };
  return (
    <Settings title="portsGroup.title">
      <Item>
        <Row title={t("portsGroup.ports")} detail={t("portsGroup.detail")}>
          <If when={ports().length}>
            <Button testID="show-extension" label={t("portsGroup.extension")} onPress={() => void showExtension()} />
          </If>
          <Button
            testID="add-port"
            label={t("portsGroup.add")}
            expanded={isAdding()}
            disabled={changing()}
            onPress={() => void (isAdding() ? leavePort() : newPort())}
          />
        </Row>
        <If when={isShown()}>
          <Label kind="note">{t("portsGroup.extensionHow")}</Label>
        </If>
        <If when={isAdding()}>
          <PortFields />
        </If>
        <If when={!portDraft()}>
          <ProblemOf subject="ports" />
        </If>
      </Item>
      <Each of={ports()} key={(p: Port) => p.port}>
        {(port) => <PortRow of={port()} />}
      </Each>
    </Settings>
  );
}

async function remove(port: Port) {
  const goOn = await confirm({
    title: t("portsGroup.askRemove", { port: port.port }),
    description: t("portsGroup.askRemoveDetail"),
    action: t("common.delete"),
  });
  if (goOn) await removePort(port.port);
}

function PortRow(props: { of: Port }) {
  const detail = () => {
    const { target, rules } = props.of;
    const isGone = target !== "" && portTargets().length > 0 && !portTargets().includes(target);
    const own = rules.length ? t("portsGroup.ownFirst", { rules: counted("rule", rules.length) }) : "";
    const rest = own && target ? t("portsGroup.rest") : "";
    const way = isGone
      ? t("portsGroup.gone", { target })
      : target
        ? t("portsGroup.goes", { rest, target: targetName(target) })
        : t("portsGroup.restByRules");
    const limits = () => {
      const { down, up } = props.of;
      const each = [
        down ? t("portsGroup.down", { speed: down }) : "",
        up ? t("portsGroup.up", { speed: up }) : "",
      ].filter((l) => l !== "");
      return each.length ? t("portsGroup.limit", { speeds: listed(each) }) : "";
    };
    const to = props.of.to ? t("portsGroup.forwards", { to: props.of.to }) : "";
    return clauses([props.of.note, to, own, way, props.of.user ? t("portsGroup.needsLogin") : "", limits()]);
  };
  const actions = (): MenuItem[] => [
    { label: t("portsGroup.copyAddress"), onSelect: () => void Clipboard.writeText(`127.0.0.1:${props.of.port}`) },
    ...(props.of.to
      ? []
      : [
          {
            label: t("portsGroup.copyCommand"),
            onSelect: () => void Clipboard.writeText(terminalCommand(props.of.port, props.of.user)),
          },
        ]),
    { type: "separator" },
    {
      label: t("common.edit"),
      onSelect: () => void editPort(props.of),
    },
    { label: t("common.remove"), destructive: true, onSelect: () => void remove(props.of) },
  ];
  return (
    <Item>
      <Row title={`127.0.0.1:${props.of.port}`} detail={detail()}>
        <Dropdown
          testID={`port-more-${props.of.port}`}
          accessibilityLabel={t("portsGroup.moreFor", { port: props.of.port })}
          disabled={changing()}
          items={actions()}
        />
      </Row>
      <Problem text={props.of.taken ? t("portsGroup.taken") : ""} />
      <If when={portDraft()?.old === props.of.port}>
        <PortFields />
      </If>
    </Item>
  );
}

function PortFields() {
  onEscape(() => void leavePort());
  const now = () => portDraft() ?? NO_DRAFT;
  const isForward = () => now().to.trim() !== "";
  /** Open from the start for a port that has any of it. */
  const showsMore = signal(!!(now().user || now().down || now().up || now().to));
  const moreSummary = () =>
    clauses([
      isForward() ? t("portsGroup.forwards", { to: now().to.trim() }) : "",
      now().user && !isForward() ? t("portsGroup.needsLogin") : "",
      now().down || now().up ? t("portsGroup.limited") : "",
    ]) || t("portsGroup.notSet");
  const ways = () => [
    // Without rules of its own it would be the port that is there already.
    ...(now().rules.length && !isForward() ? [{ value: "", title: t("portsGroup.byRules") }] : []),
    ...portTargets().map((t) => ({ value: t, title: targetName(t) })),
  ];
  return (
    <View class="gap-4 pt-1">
      <View class="flex-row gap-3">
        <Field title={t("portsGroup.port")}>
          <TextField
            testID="port-number"
            class="w-24"
            accessibilityLabel={t("portsGroup.port")}
            autoFocus
            value={now().port}
            onChange={({ value }) => changePort({ port: value.replace(/\D/g, "") })}
            onSubmit={savePort}
          />
        </Field>
        <Field title={now().rules.length && !isForward() ? t("portsGroup.restRoute") : t("portsGroup.route")}>
          <Combobox
            testID="port-target"
            inputTestID="port-target-search"
            accessibilityLabel={t("portsGroup.route")}
            placeholder={t("portsGroup.target")}
            items={ways()}
            value={now().target}
            onChange={({ value }) => changePort({ target: value })}
            empty={t("portsGroup.noTarget")}
          />
        </Field>
        <View class="flex-1">
          <Field title={t("portsGroup.note")}>
            <TextField
              testID="port-note"
              accessibilityLabel={t("portsGroup.note")}
              placeholder={t("portsGroup.optional")}
              value={now().note}
              onChange={({ value }) => changePort({ note: value })}
              onSubmit={savePort}
            />
          </Field>
        </View>
      </View>
      <If when={!isForward()}>
        <Field title={t("portsGroup.ownRules")} detail={t("portsGroup.ownRulesDetail")}>
          <View class="gap-2 pt-1">
            <Each of={now().rules} key="index">
              {(rule, at) => <OwnRule of={rule()} at={at()} />}
            </Each>
            <View class="flex-row">
              <Button
                testID="add-port-rule"
                label={t("portsGroup.addRule")}
                onPress={() => {
                  glide();
                  addPortRule();
                }}
              />
            </View>
          </View>
        </Field>
        <If when={now().rules.some(isAboutProgram)}>
          <RightsNotice />
        </If>
      </If>
      <View class="flex-row">
        <Disclosure
          testID="port-more-options"
          expanded={showsMore()}
          onPress={() => {
            glide();
            showsMore.set(!showsMore());
          }}
        >
          <Label>{t("portsGroup.advanced")}</Label>
          <Label kind="note" class="flex-1">
            {moreSummary()}
          </Label>
        </Disclosure>
      </View>
      <If when={showsMore()}>
        <MoreFields />
      </If>
      <View class="flex-row items-center justify-end gap-2">
        <View class="flex-1">
          <ProblemOf subject="ports" />
        </View>
        <Button testID="cancel-port" label={t("common.cancel")} disabled={changing()} onPress={closePort} />
        <Button
          testID="save-port-way"
          variant="primary"
          label={t("common.save")}
          busy={changing()}
          onPress={savePort}
        />
      </View>
    </View>
  );
}

/** What few ports have: one address they lead to, a password, and limits. */
function MoreFields() {
  const now = () => portDraft() ?? NO_DRAFT;
  const hasPassword = () => ports().some((p) => p.port === now().old && p.user !== "");
  return (
    <>
      <Field title={t("portsGroup.forward")} detail={t("portsGroup.forwardDetail")}>
        <TextField
          testID="port-to"
          accessibilityLabel={t("portsGroup.forward")}
          placeholder="db.example.com:5432"
          value={now().to}
          onChange={({ value }) => {
            // What only a proxy has comes and goes with the first letter.
            if ((value.trim() === "") !== (now().to.trim() === "")) glide();
            changePort({ to: value });
          }}
          onSubmit={savePort}
        />
      </Field>
      <If when={now().to.trim() === ""}>
        <Field title={t("portsGroup.password")} detail={t("portsGroup.passwordDetail")}>
          <View class="flex-row gap-3 pt-1">
            <TextField
              testID="port-user"
              class="flex-1"
              accessibilityLabel={t("portsGroup.user")}
              placeholder={t("portsGroup.user")}
              value={now().user}
              onChange={({ value }) => changePort({ user: value })}
              onSubmit={savePort}
            />
            <TextField
              testID="port-password"
              class="flex-1"
              masked
              accessibilityLabel={t("portsGroup.password")}
              placeholder={hasPassword() ? t("portsGroup.passwordKeep") : t("portsGroup.password")}
              value={now().password}
              onChange={({ value }) => changePort({ password: value })}
              onSubmit={savePort}
            />
          </View>
        </Field>
      </If>
      <View class="gap-1">
        <View class="flex-row gap-3">
          <LimitField
            testID="port-down"
            title={t("portsGroup.limitDown")}
            value={now().down}
            onChange={(down) => changePort({ down })}
          />
          <LimitField
            testID="port-up"
            title={t("portsGroup.limitUp")}
            value={now().up}
            onChange={(up) => changePort({ up })}
          />
        </View>
        <Label kind="note">{t("portsGroup.limitDetail")}</Label>
      </View>
    </>
  );
}

function LimitField(props: { testID: string; title: string; value: string; onChange: (value: string) => void }) {
  return (
    <View class="flex-1">
      <Field title={props.title}>
        <TextField
          testID={props.testID}
          accessibilityLabel={props.title}
          placeholder={t("portsGroup.unlimited")}
          value={props.value}
          onChange={({ value }) => props.onChange(value.replace(/[^\d.]/g, ""))}
          onSubmit={savePort}
        />
      </Field>
    </View>
  );
}

function OwnRule(props: { of: PortRule; at: number }) {
  const targets = () => ["REJECT", ...portTargets()].map((t) => ({ value: t, title: targetName(t) }));
  return (
    <View class="flex-row items-center gap-2">
      <ConditionFields
        of={props.of}
        quiet={props.of.value !== ""}
        onChange={(condition) => changePortRule(props.at, condition)}
        onSubmit={() => void savePort()}
      />
      <Combobox
        class="w-40"
        testID={`port-rule-target-${props.at}`}
        accessibilityLabel={t("portsGroup.goesTo")}
        items={targets()}
        value={props.of.target}
        onChange={({ value }) => changePortRule(props.at, { target: value })}
        empty={t("portsGroup.noTarget")}
      />
      <IconButton
        testID={`remove-port-rule-${props.at}`}
        icon="x"
        label={t("portsGroup.removeRule")}
        onPress={() => {
          glide();
          removePortRule(props.at);
        }}
      />
    </View>
  );
}
