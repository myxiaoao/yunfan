// The other devices of the network that use the proxy, and where each goes.
import { cleanup, View, type JSX } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Device } from "app-native";
import { devices, devicesProblem, loadDevices, saveDevice, savingDevice, titleOf } from "./devices";
import { showMaker } from "./connection-view";
import { newDraft } from "./drafts";
import { bytes, dateTime, rate } from "./format";
import { kindOfWay } from "./groups";
import { counted, t } from "./i18n";
import { openSettings } from "./navigation";
import { PageBar } from "./PageBar";
import { targetName, targets } from "./rules";
import { settings } from "./settings";
import { Button } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Baseline, Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListEditor, ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { Select } from "./ui/select";
import { WayMark } from "./ui/way";

const REFRESH_MS = 2000;

/** The device that gets a name, what it is called so far, and what is typed of the name. */
const naming = newDraft<{ key: string; title: string; name: string }>((d) =>
  t("devicesView.nameOf", { name: d.title }),
);

/** `tabs` are those of the page it is a view of. */
export function DevicesView(props: { tabs: JSX.Element }) {
  void loadDevices();
  const timer = setInterval(() => void loadDevices(), REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const isShared = () => settings().share !== "off";
  const nothing = () => {
    if (!devices()) return "";
    if (isShared()) return t("devicesView.none");
    return t("devicesView.notShared");
  };
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.connections")}
        about={devices()?.length ? counted("device", devices()!.length) : ""}
        below={props.tabs}
      >
        <Button testID="open-share" label={t("devicesView.settings")} onPress={() => openSettings("sharing")} />
      </PageBar>
      <Above when={devicesProblem() !== "" || !!devices()?.length}>
        <Problem text={devicesProblem()} />
        <If when={isShared() && devices()?.length}>
          <Label kind="note">{t("devicesView.effect")}</Label>
        </If>
        <If when={!isShared() && devices()?.length}>
          <Label kind="note">{t("devicesView.closed")}</Label>
        </If>
      </Above>
      <List
        each={devices() ?? []}
        estimatedItemSize={44}
        keyExtractor={(d: Device) => d.key}
        empty={<Empty text={nothing()} />}
      >
        {(device: () => Device) => (
          <If when={naming.now()?.key === device().key} else={<DeviceRow of={device()} />}>
            <NameRow of={device()} />
          </If>
        )}
      </List>
    </View>
  );
}

function DeviceRow(props: { of: Device }) {
  const about = () => [props.of.name ? props.of.ip : "", props.of.key !== props.of.ip ? props.of.key : ""];
  const today = () => props.of.todayDownload + props.of.todayUpload;
  const now = () => {
    const { connections, last } = props.of;
    if (connections) return counted("connection", connections);
    if (!last) return t("devicesView.offline");
    const isToday = dateTime(last).slice(0, 10) === dateTime(Date.now()).slice(0, 10);
    return t("devicesView.lastSeen", { time: isToday ? dateTime(last).slice(11) : dateTime(last).slice(5, 10) });
  };
  // One that goes by the rules says so, as an empty choice would look like a fault.
  const ways = () => [
    { value: "", label: t("devicesView.byRules") },
    ...targets().map((t) => ({ value: t, label: targetName(t) })),
  ];
  const actions = (): MenuItem[] => [
    {
      label: t("devicesView.connections"),
      disabled: !props.of.connections,
      onSelect: () => showMaker(titleOf(props.of)),
    },
    { type: "separator" },
    {
      label: t("devicesView.rename"),
      onSelect: () => void naming.open({ key: props.of.key, title: titleOf(props.of), name: props.of.name }),
    },
    { type: "separator" },
    {
      label: t("devicesView.forget"),
      destructive: true,
      disabled: !props.of.name && !props.of.target,
      onSelect: () => void saveDevice(props.of, { name: "", target: "" }),
    },
  ];
  return (
    <ListRow divided menu={savingDevice() ? undefined : actions()}>
      <Baseline>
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
        <Clipped
          kind="note"
          class="w-28 text-end tabular-nums"
          text={today() ? t("devicesView.today", { traffic: bytes(today()) }) : ""}
          detail={t("connections.moved", { down: bytes(props.of.todayDownload), up: bytes(props.of.todayUpload) })}
        />
      </Baseline>
      <View class="w-36 flex-row items-center">
        <WayMark of={kindOfWay(props.of.target)} off={!props.of.target} />
        <Select
          testID={`device-target-${props.of.key}`}
          accessibilityLabel={t("devicesView.route", { name: titleOf(props.of) })}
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
        accessibilityLabel={t("devicesView.moreFor", { name: titleOf(props.of) })}
        disabled={savingDevice()}
        items={actions()}
      />
    </ListRow>
  );
}

function NameRow(props: { of: Device }) {
  onEscape(() => void naming.leave());
  const save = async () => {
    if (await saveDevice(props.of, { name: naming.now()?.name ?? "" })) naming.close();
  };
  return (
    <ListEditor>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="device-name"
          class="flex-1"
          accessibilityLabel={t("devicesView.name")}
          placeholder={t("devicesView.namePlaceholder")}
          autoFocus
          value={naming.now()?.name ?? ""}
          onChange={({ value }) => naming.change({ name: value })}
          onSubmit={save}
        />
        <Button testID="cancel-name" label={t("common.cancel")} onPress={naming.close} />
        <Button testID="save-name" variant="primary" label={t("common.save")} busy={savingDevice()} onPress={save} />
      </View>
    </ListEditor>
  );
}
