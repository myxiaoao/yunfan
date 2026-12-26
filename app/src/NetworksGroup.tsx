// The settings of the networks with a mode or a way of their own.
import { cleanup, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Network } from "app-native";
import { clauses, t } from "./i18n";
import { groups, message, MODES } from "./kernel";
import {
  changeNetwork,
  closeNetwork,
  currentRouter,
  editNetwork,
  isKnown,
  leaveNetwork,
  loadNetworks,
  mainGroup,
  networkDraft,
  networks,
  newNetwork,
  removeNetwork,
  saveNetwork,
} from "./networks";
import { targetName } from "./rules";
import { changing, reportProblem } from "./settings";
import { ProblemOf, Settings } from "./SettingRow";
import { Button } from "./ui/button";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Dropdown } from "./ui/menu";
import { Combobox, Select } from "./ui/select";
import { Item, Row } from "./ui/surface";

const REFRESH_MS = 5000;
const same = () => t("networksGroup.same");

export function NetworksGroup() {
  const load = () => loadNetworks().catch((e) => reportProblem("networks", message(e)));
  void load();
  const timer = setInterval(() => void load(), REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const router = () => currentRouter();
  const isNew = () => networkDraft() !== null && !isKnown(networkDraft()!.router);
  const detail = () => {
    const about = t("networksGroup.about");
    if (!router()) return t("networksGroup.noNetwork", { about });
    return isKnown(router()!) ? about : t("networksGroup.notSet", { about });
  };
  return (
    <Settings title="networksGroup.title">
      <Item>
        <Row title={t("networksGroup.byNetwork")} detail={detail()}>
          <Button
            testID="add-network"
            label={t("networksGroup.add")}
            expanded={isNew()}
            disabled={changing() || (!isNew() && (!router() || isKnown(router()!)))}
            onPress={() => void (isNew() ? leaveNetwork() : newNetwork())}
          />
        </Row>
        <If when={isNew()}>
          <NetworkFields />
        </If>
        <If when={!networkDraft()}>
          <ProblemOf subject="networks" />
        </If>
      </Item>
      <Each of={networks()} key={(n: Network) => n.router}>
        {(network) => <NetworkRow of={network()} />}
      </Each>
    </Settings>
  );
}

function NetworkRow(props: { of: Network }) {
  const detail = () => {
    const mode = MODES.find((m) => m.mode === props.of.mode)?.label;
    const way = props.of.target
      ? t("networksGroup.uses", { group: mainGroup(), target: targetName(props.of.target) })
      : "";
    return clauses([mode ?? "", way ?? ""]);
  };
  const actions = (): MenuItem[] => [
    { label: t("common.edit"), onSelect: () => void editNetwork(props.of) },
    { label: t("common.remove"), destructive: true, onSelect: () => void removeNetwork(props.of) },
  ];
  return (
    <Item>
      <Row
        title={props.of.name + (props.of.router === currentRouter() ? t("networksGroup.current") : "")}
        detail={detail()}
      >
        <Dropdown
          testID={`network-more-${props.of.name}`}
          accessibilityLabel={t("networksGroup.moreFor", { name: props.of.name })}
          disabled={changing()}
          items={actions()}
        />
      </Row>
      <If when={networkDraft()?.router === props.of.router}>
        <NetworkFields />
      </If>
    </Item>
  );
}

function NetworkFields() {
  onEscape(() => void leaveNetwork());
  const now = () => networkDraft() ?? { router: "", name: "", mode: "", target: "" };
  const members = () => {
    const own = groups().find((g) => g.name === mainGroup())?.members ?? [];
    // One that is chosen stays in the list when the kernel does not run.
    const names = [...new Set([...own.map((m) => m.name), ...(now().target ? [now().target] : [])])];
    return [{ value: "", title: same() }, ...names.map((name) => ({ value: name, title: targetName(name) }))];
  };
  return (
    <View class="gap-4 pt-1">
      <View class="flex-row gap-3">
        <View class="flex-1">
          <Field title={t("networksGroup.name")}>
            <TextField
              testID="network-name"
              accessibilityLabel={t("networksGroup.name")}
              placeholder={t("networksGroup.namePlaceholder")}
              autoFocus
              value={now().name}
              onChange={({ value }) => changeNetwork({ name: value })}
              onSubmit={saveNetwork}
            />
          </Field>
        </View>
        <Field title={t("networksGroup.mode")}>
          <Select
            testID="network-mode"
            accessibilityLabel={t("networksGroup.mode")}
            of={[{ value: "", label: same() }, ...MODES.map((m) => ({ value: m.mode as string, label: m.label }))]}
            value={now().mode}
            onChange={({ value }) => changeNetwork({ mode: value })}
          />
        </Field>
        <Field title={t("networksGroup.routeOf", { group: mainGroup() })}>
          <Combobox
            testID="network-target"
            inputTestID="network-target-search"
            accessibilityLabel={t("networksGroup.routeOf", { group: mainGroup() })}
            items={members()}
            value={now().target}
            onChange={({ value }) => changeNetwork({ target: value })}
            empty={t("networksGroup.noRoute")}
          />
        </Field>
      </View>
      <View class="flex-row items-center justify-end gap-2">
        <View class="flex-1">
          <ProblemOf subject="networks" />
        </View>
        <Button testID="cancel-network" label={t("common.cancel")} disabled={changing()} onPress={closeNetwork} />
        <Button
          testID="save-network"
          variant="primary"
          label={t("common.save")}
          busy={changing()}
          onPress={saveNetwork}
        />
      </View>
    </View>
  );
}
