// The ports of this Mac that devices of the Tailscale network asked for, and who may connect to those that are open.
import type { MenuItem } from "nsh/desktop";
import type { AskedPort } from "app-native";
import { recent } from "./format";
import { counted, listed, t } from "./i18n";
import { changing, settings } from "./settings";
import { tailnetDevices } from "./tailnet";
import {
  allowPort,
  askedKey,
  askedPorts,
  asksFor,
  devicesOf,
  ignorePort,
  isClosed,
  offerPort,
  runningPorts,
  setPortDevices,
  unusedPorts,
} from "./tailscale";
import { Button } from "./ui/button";
import { aboutOpen, KINDS, portName } from "./port-names";
import { Dropdown } from "./ui/menu";
import { Item, Row } from "./ui/surface";

export function AskedPorts() {
  return (
    <Each of={askedPorts()} key={askedKey}>
      {(asked: () => AskedPort) => (
        <Item>
          <Row title={asksFor(asked())} detail={t("tailscale.asked", { time: recent(asked().at) })}>
            <Button
              testID={`ignore-port-${asked().port}`}
              label={t("tailscale.ignore")}
              accessibilityLabel={t("tailscale.ignorePort", { port: asked().port })}
              disabled={changing()}
              onPress={() => void ignorePort(asked().port)}
            />
            <Button
              testID={`allow-port-${asked().port}`}
              variant="primary"
              label={t("tailscale.allow")}
              accessibilityLabel={t("tailscale.allowPort", { port: asked().port, device: asked().device })}
              busy={changing()}
              onPress={() => void allowPort(asked().port, asked().from)}
            />
          </Row>
        </Item>
      )}
    </Each>
  );
}

/** Services by their names, for those who do not know the ports: first what runs here, then all by their kind. */
export function OfferedPorts() {
  const offer = (port: number) => ({ label: portName(port), onSelect: () => void offerPort(port) });
  const items = (): MenuItem[] => {
    const kinds = KINDS.map(({ title, ports }) => ({
      label: t(title),
      submenu: ports.map(([port]) => ({ ...offer(port), disabled: !isClosed(port) })),
    }));
    if (!runningPorts().length) return kinds;
    return [
      { label: t("tailscale.runsHere"), disabled: true },
      ...runningPorts().map(offer),
      { type: "separator" },
      ...kinds,
    ];
  };
  return <Dropdown testID="offered-ports" label={t("tailscale.addService")} disabled={changing()} items={items()} />;
}

export function OpenPorts() {
  return <Each of={settings().tailscalePorts}>{(port: () => number) => <OpenPort port={port()} />}</Each>;
}

function OpenPort(props: { port: number }) {
  const only = () => devicesOf(props.port);
  const names = () => only()?.map((d) => d.title) ?? [];
  const who = () => {
    if (!only()) return t("tailscale.allDevices");
    if (!names().length) return t("tailscale.noDevice");
    return names().length === 1 ? names()[0]! : counted("device", names().length);
  };
  const detail = () => {
    const all = names().length > 1 ? [listed(names())] : [];
    const about = unusedPorts().includes(props.port) ? t("tailscale.portUnused") : "";
    return [...all, aboutOpen(props.port) || about].filter((part) => part !== "").join(" · ");
  };
  return (
    <Item>
      <Row title={portName(props.port)} detail={detail()}>
        <Dropdown
          testID={`port-devices-${props.port}`}
          label={who()}
          accessibilityLabel={t("tailscale.whoMay", { port: props.port, who: who() })}
          disabled={changing()}
          items={choices(props.port)}
        />
      </Row>
    </Item>
  );
}

/** All devices, or any of those there are. One that may and is not in the network any more is there too. */
function choices(port: number): MenuItem[] {
  const only = devicesOf(port);
  const chosen = (only ?? []).map((d) => d.address);
  const others = (tailnetDevices() ?? []).filter((d) => !d.own);
  const isListed = (address: string) => others.some((d) => d.addresses.includes(address));
  const all = [
    ...others.map((d) => ({ title: d.title, address: chosen.find((a) => d.addresses.includes(a)) ?? d.addresses[0]! })),
    ...(only ?? []).filter((d) => !isListed(d.address)),
  ];
  return [
    { label: t("tailscale.allDevices"), checked: !only, onSelect: () => void setPortDevices(port, null) },
    { type: "separator" },
    ...all.map((d) => {
      const isChosen = chosen.includes(d.address);
      const next = isChosen ? chosen.filter((a) => a !== d.address) : [...chosen, d.address];
      return { label: d.title, checked: isChosen, onSelect: () => void setPortDevices(port, next) };
    }),
  ];
}
