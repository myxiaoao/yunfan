// The other devices of the network that use the proxy, and where each goes.
import { cleanup, signal, View, type JSX } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Device } from "app-native";
import { devices, devicesProblem, loadDevices, saveDevice, savingDevice, titleOf } from "./devices";
import { dateTime, rate } from "./format";
import { openSettings } from "./navigation";
import { PageBar } from "./PageBar";
import { targetName, targets } from "./rules";
import { settings } from "./settings";
import { Button } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { confirmDiscard } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListEditor, ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { Select } from "./ui/select";

const REFRESH_MS = 2000;

/** The device that gets a name, and what is typed of it. */
const naming = signal<{ key: string; name: string } | null>(null);

/** `tabs` are those of the page it is a view of. */
export function DevicesView(props: { tabs: JSX.Element }) {
  void loadDevices();
  const timer = setInterval(() => void loadDevices(), REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const isShared = () => settings().share !== "off";
  const nothing = () => {
    if (!devices()) return "";
    if (isShared()) return "还没有设备使用这台电脑的代理。按“设置 → 端口和共享”里的说明设置其他设备。";
    return "开放给局域网设备后，可以在这里看到它们，并单独指定线路。";
  };
  return (
    <View class="flex-1">
      <PageBar>
        {props.tabs}
        <Label kind="detail" class="flex-1 px-1 tabular-nums">
          {devices()?.length ? `${devices()!.length} 个设备` : ""}
        </Label>
        <Button testID="open-share" label="局域网设置" onPress={() => openSettings("sharing")} />
      </PageBar>
      <Above when={devicesProblem() !== "" || !!devices()?.length}>
        <Problem text={devicesProblem()} />
        <If when={isShared() && devices()?.length}>
          <Label kind="note" class="px-1">
            改动线路后，现有连接会断开。
          </Label>
        </If>
        <If when={!isShared() && devices()?.length}>
          <Label kind="note" class="px-1">
            现在没有对局域网设备开放，下面的线路暂时不起作用。
          </Label>
        </If>
      </Above>
      <List
        each={devices() ?? []}
        estimatedItemSize={44}
        keyExtractor={(d: Device) => d.key}
        empty={<Empty text={nothing()} />}
      >
        {(device: () => Device) => (
          <If when={naming()?.key === device().key} else={<DeviceRow of={device()} />}>
            <NameRow of={device()} />
          </If>
        )}
      </List>
    </View>
  );
}

function DeviceRow(props: { of: Device }) {
  const about = () => [props.of.name ? props.of.ip : "", props.of.key !== props.of.ip ? props.of.key : ""];
  const now = () => {
    const { connections, last } = props.of;
    if (connections) return `${connections} 个连接`;
    return last ? `上次 ${dateTime(last).slice(11)}` : "不在线";
  };
  // One that goes by the rules says so, as an empty choice would look like a fault.
  const ways = () => [{ value: "", label: "按规则" }, ...targets().map((t) => ({ value: t, label: targetName(t) }))];
  const actions = (): MenuItem[] => [
    { label: "改名…", onSelect: () => naming.set({ key: props.of.key, name: props.of.name }) },
    { type: "separator" },
    {
      label: "忘记这个设备",
      destructive: true,
      disabled: !props.of.name && !props.of.target,
      onSelect: () => void saveDevice(props.of, { name: "", target: "" }),
    },
  ];
  return (
    <ListRow divided menu={savingDevice() ? undefined : actions()}>
      <Clipped class="flex-1" text={titleOf(props.of)} />
      <Clipped
        kind="note"
        class="flex-1"
        text={about()
          .filter((p) => p !== "")
          .join(" · ")}
      />
      <Label kind="note" class="w-20 text-end tabular-nums">
        {now()}
      </Label>
      <Label kind="note" class="w-20 text-end tabular-nums">
        {rate(props.of.download)}
      </Label>
      <View class="w-28 items-end">
        <Select
          testID={`device-target-${props.of.key}`}
          accessibilityLabel={`${titleOf(props.of)} 的线路`}
          quiet
          disabled={savingDevice()}
          of={ways()}
          value={props.of.target}
          other={targetName(props.of.target)}
          onChange={({ value }) => void saveDevice(props.of, { target: value })}
        />
      </View>
      <Dropdown
        testID={`device-more-${props.of.key}`}
        accessibilityLabel={`${titleOf(props.of)} 的更多操作`}
        disabled={savingDevice()}
        items={actions()}
      />
    </ListRow>
  );
}

function NameRow(props: { of: Device }) {
  const close = () => naming.set(null);
  onEscape(async () => {
    const isChanged = naming()?.name !== props.of.name;
    if (!isChanged || (await confirmDiscard(`「${titleOf(props.of)}」的名称`))) close();
  });
  const save = async () => {
    if (await saveDevice(props.of, { name: naming()?.name ?? "" })) close();
  };
  return (
    <ListEditor>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="device-name"
          class="flex-1"
          accessibilityLabel="设备名称"
          placeholder="名称，例如 客厅电视"
          autoFocus
          value={naming()?.name ?? ""}
          onChange={({ value }) => naming.set({ key: props.of.key, name: value })}
          onSubmit={save}
        />
        <Button testID="cancel-name" label="取消" onPress={close} />
        <Button testID="save-name" variant="primary" label="保存" busy={savingDevice()} onPress={save} />
      </View>
    </ListEditor>
  );
}
