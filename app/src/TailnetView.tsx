// The devices of the Tailscale network, each with its connections.
import { Clipboard, resource, signal, View, windowSize, type JSX } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { Tailscale, type Connection, type TailnetDevice } from "app-native";
import { age, ConnectionDetails, maker, port } from "./ConnectionDetails";
import { ROOM_FOR_FOUR } from "./connection-view";
import { DeviceWay } from "./DeviceWay";
import { bytes, duration, rate } from "./format";
import { clauses, counted, t } from "./i18n";
import { disconnect } from "./kernel";
import { openSettings } from "./navigation";
import { PageBar } from "./PageBar";
import { keepLooking } from "./seen";
import { settings } from "./settings";
import {
  askDevices,
  asking,
  connectionsOf,
  endsSoon,
  factsOf,
  isFromTailnet,
  isToThisMac,
  links,
  linkText,
  loadTailnetDevices,
  lookForIpv6,
  otherConnections,
  relayAdvice,
  savingTarget,
  setDeviceTarget,
  statusText,
  systemOf,
  tailnetDevices,
  tailnetProblem,
  todayOf,
} from "./tailnet";
import { lookAtTailnet, tailnet } from "./tailscale";
import { Button, IconButton, Tile } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { CopyButton } from "./ui/copy";
import { Dialog } from "./ui/dialog";
import { Baseline, Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";

const REFRESH_MS = 3000;

/** A line of the list: a device, one of the connections below it, or the title of those to no device. */
interface Line {
  key: string;
  device?: TailnetDevice;
  connection?: Connection;
}

/** `tabs` are those of the page it is a view of. */
export function TailnetView(props: { tabs: JSX.Element }) {
  const device = signal<string | null>(null);
  const connection = signal<Connection | null>(null);
  const load = () => Promise.all([lookAtTailnet(), loadTailnetDevices()]);
  void load().then(() => {
    const isUnknown = (d: TailnetDevice) => d.online && !d.own && !links()[d.name];
    return askDevices((tailnetDevices() ?? []).filter(isUnknown).map((d) => d.name));
  });
  keepLooking(load, REFRESH_MS);
  const isOn = () => tailnet()?.state === "on";
  const devices = () => (isOn() ? (tailnetDevices() ?? []) : []);
  const lines = (): Line[] => {
    const of = (all: Connection[]) => all.map((connection) => ({ key: connection.id, connection }));
    const others = isOn() ? otherConnections() : [];
    return [
      ...devices().flatMap((device) => [{ key: device.name, device }, ...of(connectionsOf(device))]),
      ...(others.length ? [{ key: "others" }, ...of(others)] : []),
    ];
  };
  const nothing = () => {
    if (!tailnet()) return "";
    return isOn() ? t("tailnet.loading") : t("tailnet.notConnected");
  };
  const count = () => devices().filter((d) => d.online).length;
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.connections")}
        about={
          devices().length
            ? clauses([counted("device", devices().length), t("tailnet.countOnline", { count: count() })])
            : ""
        }
        below={props.tabs}
      >
        <Button
          testID="ask-devices"
          label={t("tailnet.ask")}
          busy={asking().length > 0}
          disabled={count() < 2}
          onPress={() => void askDevices()}
        />
        <Button testID="open-tailscale" label={t("tailnet.settings")} onPress={() => openSettings("tailscale")} />
      </PageBar>
      <Above when={isOn() && tailnetProblem() !== ""}>
        <Problem text={tailnetProblem()} />
      </Above>
      <List
        each={lines()}
        estimatedItemSize={44}
        keyExtractor={(line: Line) => line.key}
        empty={<Empty text={nothing()} />}
      >
        {(line: () => Line) => (
          <If
            when={line().device}
            else={
              <If
                when={line().connection}
                else={
                  <ListRow divided>
                    <Label kind="detail">{t("tailnet.others")}</Label>
                  </ListRow>
                }
              >
                {(c) => <ConnectionRow of={c()} onOpen={() => connection.set(c())} />}
              </If>
            }
          >
            {(d) => <DeviceRow of={d()} onOpen={() => device.set(d().name)} />}
          </If>
        )}
      </List>
      <Dialog open={device() !== null} accessibilityLabel={t("tailnet.details")} onClose={() => device.set(null)}>
        <If when={device()}>{(name) => <DeviceDetails name={name()} onClose={() => device.set(null)} />}</If>
      </Dialog>
      <Dialog
        open={connection() !== null}
        accessibilityLabel={t("connections.details")}
        onClose={() => connection.set(null)}
      >
        <If when={connection()}>{(c) => <ConnectionDetails of={c()} onClose={() => connection.set(null)} />}</If>
      </Dialog>
    </View>
  );
}

const copy = (text: string) => void Clipboard.writeText(text);

function DeviceRow(props: { of: TailnetDevice; onOpen: () => void }) {
  const title = () => (props.of.own ? t("tailnet.thisMac", { name: props.of.title }) : props.of.title);
  const today = () => (todayOf(props.of) ? t("devicesView.today", { traffic: bytes(todayOf(props.of)) }) : "");
  // The choice of a way takes the place, and the details have it too.
  const hasRoom = () => !settings().tailscaleExit || windowSize().width >= ROOM_FOR_FOUR;
  const actions = (): MenuItem[] => [
    { label: t("tailnet.show"), onSelect: props.onOpen },
    {
      label: t("tailnet.askOne"),
      disabled: props.of.own || !props.of.online || asking().includes(props.of.name),
      onSelect: () => void askDevices([props.of.name]),
    },
    { type: "separator" },
    ...props.of.addresses.map((a) => ({ label: t("tailnet.copy", { text: a }), onSelect: () => copy(a) })),
    { label: t("tailnet.copy", { text: props.of.name }), onSelect: () => copy(props.of.name) },
  ];
  return (
    <ListRow divided menu={actions()}>
      <Tile
        testID={`tailnet-${props.of.title}`}
        accessibilityLabel={clauses([
          t("tailnet.showOf", { name: props.of.title }),
          props.of.addresses[0] ?? "",
          statusText(props.of),
          linkText(props.of),
        ])}
        class="min-w-0 flex-1 flex-row items-center"
        onPress={props.onOpen}
      >
        <Baseline>
          <Clipped class="flex-1" text={title()} detail={props.of.name} />
          <Clipped
            kind="note"
            class="flex-1 tabular-nums"
            text={[props.of.addresses[0] ?? "", systemOf(props.of)].filter((part) => part !== "").join(" · ")}
          />
          <If when={hasRoom()}>
            <Clipped kind="note" class="w-32 text-end tabular-nums" text={linkText(props.of)} />
          </If>
          <Clipped
            kind="note"
            class="w-36 text-end tabular-nums"
            text={clauses([statusText(props.of), endsSoon(props.of), today()])}
          />
        </Baseline>
      </Tile>
      <If when={settings().tailscaleExit}>
        <If when={!props.of.own} else={<View class="w-36" />}>
          <DeviceWay
            testID={`tailnet-target-${props.of.title}`}
            name={props.of.title}
            target={props.of.target}
            disabled={savingTarget()}
            onChange={(target) => void setDeviceTarget(props.of.name, target)}
          />
        </If>
      </If>
      <Dropdown
        testID={`tailnet-more-${props.of.title}`}
        accessibilityLabel={t("devicesView.moreFor", { name: props.of.title })}
        items={actions()}
      />
    </ListRow>
  );
}

const portOf = (c: Connection) => c.host.slice(c.host.lastIndexOf(":") + 1);

function ConnectionRow(props: { of: Connection; onOpen: () => void }) {
  const isIncoming = () => isFromTailnet(props.of);
  const isToDevice = () => !otherConnections().some((c) => c.id === props.of.id);
  const what = () => {
    const [app, to] = [maker(props.of) || t("connections.unknown"), portOf(props.of)];
    if (isIncoming())
      return isToThisMac(props.of)
        ? t("tailnet.incoming", { port: to })
        : t("tailnet.through", { host: props.of.host });
    return isToDevice() ? t("tailnet.outgoing", { app, port: to }) : t("tailnet.toOther", { app, host: props.of.host });
  };
  const actions = (): MenuItem[] => [
    { label: t("connections.details"), onSelect: props.onOpen },
    { label: t("connections.endOne"), onSelect: () => void disconnect(props.of.id) },
  ];
  return (
    <ListRow nested menu={actions()}>
      <Tile
        testID={`tailnet-connection-${port(props.of)}`}
        accessibilityLabel={what()}
        class="min-w-0 flex-1 flex-row items-center"
        onPress={props.onOpen}
      >
        <Baseline>
          <Clipped kind="detail" class="flex-1" text={what()} />
          <Label kind="note" class="w-10">
            {props.of.network.toUpperCase()}
          </Label>
          <Label kind="note" class="w-20 text-end tabular-nums">
            {rate(props.of.download + props.of.upload)}
          </Label>
          <Label kind="note" class="w-20 text-end tabular-nums">
            {bytes(props.of.downloadTotal + props.of.uploadTotal)}
          </Label>
          <Label kind="note" class="w-16 text-end tabular-nums">
            {duration(age(props.of))}
          </Label>
        </Baseline>
      </Tile>
      <IconButton
        quiet
        small
        icon="x"
        label={t("connections.endOf", { host: what() })}
        onPress={() => void disconnect(props.of.id)}
      />
    </ListRow>
  );
}

function DeviceDetails(props: { name: string; onClose: () => void }) {
  // The list keeps what it was told of a device for a while.
  const now = resource(() => Tailscale.device(props.name).catch(() => null));
  void lookForIpv6();
  keepLooking(() => now.refetch(), REFRESH_MS);
  const device = () => now() ?? tailnetDevices()?.find((d) => d.name === props.name) ?? null;
  const text = () => factsOf(device()!).map((fact) => `${fact.name}: ${fact.value}`);
  return (
    <If when={device()} else={<Label kind="detail">{t("tailnet.gone")}</Label>}>
      {(d) => (
        <>
          <Label kind="title">{d().own ? t("tailnet.thisMac", { name: d().title }) : d().title}</Label>
          <View class="gap-2">
            <Each of={factsOf(d())} key={(fact) => fact.name}>
              {(fact) => (
                <Baseline class="gap-3">
                  <Label kind="note" class="w-24">
                    {fact().name}
                  </Label>
                  <Label kind="detail" tone="strong" class="flex-1 select-text">
                    {fact().value}
                  </Label>
                </Baseline>
              )}
            </Each>
          </View>
          <If when={relayAdvice(d())}>
            <Label kind="note">{relayAdvice(d())}</Label>
          </If>
          <View class="flex-row justify-end gap-2">
            <If when={!d().own && d().online}>
              <Button
                testID="ask-device"
                label={t("tailnet.askOne")}
                busy={asking().includes(d().name)}
                onPress={() => void askDevices([d().name])}
              />
            </If>
            <CopyButton testID="copy-device" label={t("tailnet.copyAll")} text={() => text().join("\n")} />
            <Button testID="close-device" label={t("common.close")} onPress={props.onClose} />
          </View>
        </>
      )}
    </If>
  );
}
