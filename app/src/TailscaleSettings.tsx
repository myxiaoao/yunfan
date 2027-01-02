// The user's Tailscale network: how this Mac stands with it, and what its devices may use here.
import { View, type JSX } from "nsh";
import { showTailnet } from "./connection-view";
import { listed, t } from "./i18n";
import { loadPorts, portTargets } from "./ports";
import { targetName } from "./rules";
import { keepLooking } from "./seen";
import { ProblemOf, Settings, Switch } from "./SettingRow";
import { authorize, changing, settings } from "./settings";
import { loadTailnetDevices } from "./tailnet";
import {
  changeTailscaleDraft,
  editTailscale,
  leaveTailscaleDraft,
  logIn,
  loginEnds,
  logOut,
  lookAtOwnDevice,
  lookAtPorts,
  lookAtTailnet,
  openConsole,
  ownDevice,
  saveTailscaleDraft,
  setTailscale,
  setTailscaleAwake,
  setTailscaleExit,
  setTailscaleRelay,
  setTailscaleRoutes,
  showFiles,
  tailnet,
  tailscaleDraft,
  type TailscaleField,
} from "./tailscale";
import { AskedPorts, OfferedPorts, OpenPorts } from "./TailscalePorts";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Combobox } from "./ui/select";
import { Item, Row } from "./ui/surface";

/** A login in the browser is to show here soon. */
const REFRESH_MS = 3000;

export function TailscaleSettings() {
  const look = () => Promise.all([lookAtTailnet().then(lookAtOwnDevice), lookAtPorts(), loadTailnetDevices()]);
  if (settings().tailscale) void look();
  // The relays can go by all that a port can.
  void loadPorts().catch(() => {});
  keepLooking(() => settings().tailscale && look(), REFRESH_MS);
  const networksText = () => {
    const networks = settings().tailscaleNetworks;
    if (!networks.length) return t("tailscale.networksNone");
    return t("tailscale.networksShared", { networks: listed(networks) });
  };
  const directText = () => {
    const port = settings().tailscaleDirectPort;
    return port ? t("tailscale.directFixed", { port }) : t("tailscale.directAny");
  };
  const relayWays = () => {
    const now = settings().tailscaleRelay;
    const all = portTargets().filter((target) => target !== "DIRECT");
    // One that is gone is still what was chosen.
    const names = now && !all.includes(now) ? [now, ...all] : all;
    return [
      { value: "", title: targetName("DIRECT") },
      ...names.map((name) => ({ value: name, title: targetName(name) })),
    ];
  };
  const exitText = () => {
    if (!settings().tailscaleExit) return t("tailscale.exitAbout");
    // It is offered once the network lets it, and nothing is known while the kernel loads its config.
    if (!ownDevice()) return t("tailscale.exitAbout");
    return ownDevice()!.exit ? t("tailscale.exitOn") : t("tailscale.exitWaits");
  };
  const isServing = () =>
    settings().tailscalePorts.length > 0 || settings().tailscaleNetworks.length > 0 || settings().tailscaleExit;
  const isOn = () => settings().tailscale;
  const is = (state: string) => isOn() && tailnet()?.state === state;
  const detail = () => {
    if (!isOn()) return t("tailscale.about");
    if (is("stopped")) return t("tailscale.stopped");
    if (is("locked")) return t("tailscale.lockedDetail");
    if (is("login")) return tailnet()!.login ? t("tailscale.loginDetail") : t("tailscale.preparing");
    if (is("approval")) return t("tailscale.approval");
    if (!is("on")) return t("tailscale.connecting");
    if (ownDevice()?.online === false) return t("tailscale.offline");
    const reach = settings().tun ? "" : t("tailscale.needsTun");
    const more = loginEnds() ? t("tailscale.endsDetail", { date: loginEnds() }) : reach;
    return t("tailscale.connected", { network: tailnet()!.network, more });
  };
  return (
    <>
      <Settings title="tailscale.title">
        <Item>
          <Row title={t("tailscale.join")} detail={detail()}>
            <If when={is("login") && tailnet()!.login}>
              <Button testID="tailscale-login" variant="primary" label={t("tailscale.logIn")} onPress={logIn} />
            </If>
            <If when={is("locked")}>
              <Button
                testID="tailscale-authorize"
                label={t("tailscale.authorize")}
                busy={changing()}
                onPress={() => void authorize().then(lookAtTailnet)}
              />
            </If>
            <If when={is("on")}>
              <Button testID="see-tailnet" label={t("tailnet.seeDevices")} onPress={showTailnet} />
            </If>
            <If when={is("on") || is("approval")}>
              <Button
                testID="tailscale-logout"
                label={t("tailscale.logOut")}
                disabled={changing()}
                onPress={() => void logOut()}
              />
            </If>
            <Switch id="tailscale" label={t("tailscale.join")} on={isOn()} onChange={setTailscale} />
          </Row>
          <ProblemOf subject="authorize" />
          <If when={!tailscaleDraft()}>
            <ProblemOf subject="tailscale" />
          </If>
        </Item>
        <If when={isOn()}>
          <If when={is("on") && !settings().tailscaleServer}>
            <Item>
              <Row title={t("tailscale.console")} detail={t("tailscale.consoleDetail")}>
                <Button testID="tailscale-console" label={t("tailscale.openConsole")} onPress={openConsole} />
              </Row>
            </Item>
          </If>
          <Item>
            <Row title={t("tailscale.routes")} detail={t("tailscale.routesDetail")}>
              <Switch
                id="tailscale-routes"
                label={t("tailscale.routes")}
                on={settings().tailscaleRoutes}
                onChange={setTailscaleRoutes}
              />
            </Row>
          </Item>
          <If when={isServing()}>
            <Item>
              <Row title={t("gateway.keepAwake")} detail={t("tailscale.awake")}>
                <Switch
                  id="tailscale-awake"
                  label={t("gateway.keepAwake")}
                  on={settings().tailscaleAwake}
                  onChange={setTailscaleAwake}
                />
              </Row>
            </Item>
          </If>
          <TextItem
            of="server"
            title={t("tailscale.server")}
            detail={settings().tailscaleServer || t("tailscale.official")}
            placeholder={t("tailscale.serverPlaceholder")}
          />
          <TextItem
            of="direct"
            title={t("tailscale.direct")}
            detail={directText()}
            placeholder={t("tailscale.directPlaceholder")}
          />
          <Item>
            <Row
              title={t("tailscale.relay")}
              detail={settings().tailscaleRelay ? t("tailscale.relayBy") : t("tailscale.relayDirect")}
            >
              <Combobox
                class="w-48"
                testID="tailscale-relay"
                inputTestID="tailscale-relay-search"
                accessibilityLabel={t("tailscale.relay")}
                disabled={changing()}
                items={relayWays()}
                value={settings().tailscaleRelay}
                onChange={({ value }) => {
                  if (value !== settings().tailscaleRelay) void setTailscaleRelay(value);
                }}
                empty={t("networksGroup.noRoute")}
              />
            </Row>
          </Item>
        </If>
      </Settings>
      <If when={isOn()}>
        <Settings title="tailscale.incoming">
          <AskedPorts />
          <TextItem
            of="ports"
            title={t("tailscale.ports")}
            detail={settings().tailscalePorts.length ? t("tailscale.portsOpen") : t("tailscale.portsNone")}
            placeholder={t("tailscale.portsPlaceholder")}
          >
            <OfferedPorts />
          </TextItem>
          <OpenPorts />
          <Item>
            <Row title={t("tailscale.files")} detail={t("tailscale.filesDetail")}>
              <Button testID="tailscale-files" label={t("tailscale.showFiles")} onPress={showFiles} />
            </Row>
          </Item>
        </Settings>
        <Settings title="tailscale.through">
          <TextItem
            of="networks"
            title={t("tailscale.networks")}
            detail={networksText()}
            placeholder={t("tailscale.networksPlaceholder")}
          />
          <Item>
            <Row title={t("tailscale.exit")} detail={exitText()}>
              <Switch
                id="tailscale-exit"
                label={t("tailscale.exit")}
                on={settings().tailscaleExit}
                onChange={setTailscaleExit}
              />
            </Row>
          </Item>
        </Settings>
      </If>
    </>
  );
}

/** A setting that is put in as text, in a field that opens below it. */
function TextItem(props: {
  of: TailscaleField;
  title: string;
  detail: string;
  placeholder: string;
  children?: JSX.Element;
}) {
  const isOpen = () => tailscaleDraft()?.of === props.of;
  return (
    <Item>
      <Row title={props.title} detail={props.detail}>
        {props.children}
        <Button
          testID={`edit-tailscale-${props.of}`}
          label={t("common.edit")}
          expanded={isOpen()}
          disabled={changing()}
          onPress={() => void editTailscale(props.of)}
        />
      </Row>
      <If when={isOpen()}>
        <TextOf of={props.of} title={props.title} placeholder={props.placeholder} />
      </If>
    </Item>
  );
}

function TextOf(props: { of: TailscaleField; title: string; placeholder: string }) {
  onEscape(() => void leaveTailscaleDraft());
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        <TextField
          testID={`tailscale-${props.of}`}
          class="flex-1"
          accessibilityLabel={props.title}
          placeholder={props.placeholder}
          autoFocus
          value={tailscaleDraft()?.text ?? ""}
          onChange={({ value }) => changeTailscaleDraft({ text: value })}
          onSubmit={saveTailscaleDraft}
        />
        <Button
          testID={`save-tailscale-${props.of}`}
          variant="primary"
          label={t("common.save")}
          busy={changing()}
          onPress={saveTailscaleDraft}
        />
      </View>
      <ProblemOf subject="tailscale" />
    </View>
  );
}
