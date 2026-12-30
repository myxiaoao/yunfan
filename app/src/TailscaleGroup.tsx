// The switch for the user's Tailscale network, and how this Mac stands with it.
import { View } from "nsh";
import type { AskedPort } from "app-native";
import { showTailnet } from "./connection-view";
import { recent } from "./format";
import { t } from "./i18n";
import { keepLooking } from "./seen";
import { ProblemOf, Settings, Switch } from "./SettingRow";
import { authorize, changing, settings } from "./settings";
import {
  allowPort,
  askedPorts,
  asksFor,
  changeTailscaleDraft,
  editTailscale,
  ignorePort,
  leaveTailscaleDraft,
  logIn,
  logOut,
  lookAtPorts,
  lookAtTailnet,
  portName,
  saveTailscaleDraft,
  setTailscale,
  setTailscaleAwake,
  setTailscaleRoutes,
  tailnet,
  tailscaleDraft,
  type TailscaleField,
  unusedPorts,
} from "./tailscale";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Item, Row } from "./ui/surface";

/** A login in the browser is to show here soon. */
const REFRESH_MS = 3000;

export function TailscaleGroup() {
  void lookAtTailnet();
  void lookAtPorts();
  keepLooking(() => settings().tailscale && Promise.all([lookAtTailnet(), lookAtPorts()]), REFRESH_MS);
  const portsText = () => {
    const comma = t("tailscale.comma");
    const ports = settings().tailscalePorts;
    if (!ports.length) return t("tailscale.portsNone");
    const idle = unusedPorts().join(comma);
    const open = t("tailscale.portsOpen", { ports: ports.map(portName).join(comma) });
    return idle ? `${open}${t("tailscale.portsUnused", { ports: idle })}` : open;
  };
  const isOn = () => settings().tailscale;
  const is = (state: string) => isOn() && tailnet()?.state === state;
  const detail = () => {
    if (!isOn()) return t("tailscale.about");
    if (is("stopped")) return t("tailscale.stopped");
    if (is("locked")) return t("tailscale.lockedDetail");
    if (is("login")) return tailnet()!.login ? t("tailscale.loginDetail") : t("tailscale.preparing");
    if (is("approval")) return t("tailscale.approval");
    if (!is("on")) return t("tailscale.connecting");
    const reach = settings().tun ? "" : t("tailscale.needsTun");
    return t("tailscale.connected", { network: tailnet()!.network, reach });
  };
  return (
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
        <If when={!tailscaleDraft()}>
          <ProblemOf subject="tailscale" />
        </If>
      </Item>
      <If when={isOn()}>
        <Each of={askedPorts()} key={(a: AskedPort) => a.port}>
          {(asked) => (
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
                  accessibilityLabel={t("tailscale.allowPort", { port: asked().port })}
                  busy={changing()}
                  onPress={() => void allowPort(asked().port)}
                />
              </Row>
            </Item>
          )}
        </Each>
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
        <TextItem
          of="ports"
          title={t("tailscale.ports")}
          detail={portsText()}
          placeholder={t("tailscale.portsPlaceholder")}
        />
        <If when={settings().tailscalePorts.length}>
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
      </If>
    </Settings>
  );
}

/** A setting that is put in as text, in a field that opens below it. */
function TextItem(props: { of: TailscaleField; title: string; detail: string; placeholder: string }) {
  const isOpen = () => tailscaleDraft()?.of === props.of;
  return (
    <Item>
      <Row title={props.title} detail={props.detail}>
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
