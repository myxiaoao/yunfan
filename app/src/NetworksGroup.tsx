// The settings of the networks with a mode or a way of their own.
import { cleanup, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Network } from "app-native";
import { groups, message, MODES } from "./kernel";
import {
  changeNetwork,
  closeNetwork,
  currentRouter,
  editNetwork,
  isKnown,
  loadNetworks,
  networkDraft,
  networks,
  newNetwork,
  removeNetwork,
  saveNetwork,
} from "./networks";
import { targetName } from "./rules";
import { changing, reportProblem } from "./settings";
import { ProblemOf } from "./SettingRow";
import { Button } from "./ui/button";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Combobox, Select } from "./ui/select";
import { Group, Item, Row } from "./ui/surface";

const REFRESH_MS = 5000;
/** The group whose member a network can choose: the one most traffic goes through. */
const MAIN = "PROXY";
const SAME = "不改变";

export function NetworksGroup() {
  const load = () => loadNetworks().catch((e) => reportProblem("networks", message(e)));
  void load();
  const timer = setInterval(() => void load(), REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const router = () => currentRouter();
  const isNew = () => networkDraft() !== null && !isKnown(networkDraft()!.router);
  const detail = () => {
    const about = "在公司、家里等不同的网络自动换模式或线路，离开后恢复。";
    if (!router()) return `${about}现在没有连接网络。`;
    return isKnown(router()!) ? about : `${about}当前网络还没有设置。`;
  };
  return (
    <Group>
      <Item>
        <Row title="按网络切换" detail={detail()}>
          <Button
            testID="add-network"
            label="设置当前网络…"
            expanded={isNew()}
            disabled={changing() || (!isNew() && (!router() || isKnown(router()!)))}
            onPress={() => {
              glide();
              if (isNew()) closeNetwork();
              else newNetwork();
            }}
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
    </Group>
  );
}

function NetworkRow(props: { of: Network }) {
  const detail = () => {
    const mode = MODES.find((m) => m.mode === props.of.mode)?.label;
    const way = props.of.target ? `${MAIN} 使用 ${targetName(props.of.target)}` : "";
    return [mode, way].filter((p) => p).join("，");
  };
  const actions = (): MenuItem[] => [
    {
      label: "修改…",
      onSelect: () => {
        glide();
        editNetwork(props.of);
      },
    },
    { label: "删除", destructive: true, onSelect: () => void removeNetwork(props.of.router) },
  ];
  return (
    <Item>
      <Row title={props.of.name + (props.of.router === currentRouter() ? "（当前网络）" : "")} detail={detail()}>
        <Dropdown
          testID={`network-more-${props.of.name}`}
          accessibilityLabel={`${props.of.name} 的更多操作`}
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
  const close = () => {
    glide();
    closeNetwork();
  };
  onEscape(close);
  const now = () => networkDraft() ?? { router: "", name: "", mode: "", target: "" };
  const members = () => {
    const own = groups().find((g) => g.name === MAIN)?.members ?? [];
    // One that is chosen stays in the list when the kernel does not run.
    const names = [...new Set([...own.map((m) => m.name), ...(now().target ? [now().target] : [])])];
    return [{ value: "", title: SAME }, ...names.map((name) => ({ value: name, title: targetName(name) }))];
  };
  return (
    <View class="gap-4 pt-1">
      <View class="flex-row gap-3">
        <View class="flex-1">
          <Field title="名称">
            <TextField
              testID="network-name"
              accessibilityLabel="名称"
              placeholder="例如 公司"
              autoFocus
              value={now().name}
              onChange={({ value }) => changeNetwork({ name: value })}
              onSubmit={saveNetwork}
            />
          </Field>
        </View>
        <Field title="模式">
          <Select
            testID="network-mode"
            accessibilityLabel="模式"
            of={[{ value: "", label: SAME }, ...MODES.map((m) => ({ value: m.mode as string, label: m.label }))]}
            value={now().mode}
            onChange={({ value }) => changeNetwork({ mode: value })}
          />
        </Field>
        <Field title={`${MAIN} 的线路`}>
          <Combobox
            testID="network-target"
            inputTestID="network-target-search"
            accessibilityLabel={`${MAIN} 的线路`}
            items={members()}
            value={now().target}
            onChange={({ value }) => changeNetwork({ target: value })}
            empty="没有符合的线路"
          />
        </Field>
      </View>
      <View class="flex-row items-center justify-end gap-2">
        <View class="flex-1">
          <ProblemOf subject="networks" />
        </View>
        <Button testID="cancel-network" label="取消" disabled={changing()} onPress={close} />
        <Button testID="save-network" variant="primary" label="保存" busy={changing()} onPress={saveNetwork} />
      </View>
    </View>
  );
}
