// Whether the gateway has all it needs, what to type in on other devices, and which of them came.
import { Clipboard, signal, View } from "nsh";
import { showDevices } from "./connection-view";
import { loadDevices, titleOf } from "./devices";
import { devicesThere, gateway, lookAtGateway } from "./gateway";
import { counted, listed, t } from "./i18n";
import { isRunning } from "./kernel";
import { keepLooking } from "./seen";
import { changing, setKeepAwake, settings } from "./settings";
import { Button } from "./ui/button";
import { Switch } from "./ui/choice";
import { Check } from "./ui/notice";
import { Baseline, Label } from "./ui/label";
import { Item, Row } from "./ui/surface";

const REFRESH_MS = 5000;
/** The devices that are named. */
const NAMED = 3;

export function GatewayStatus() {
  const look = () => {
    void lookAtGateway().catch(() => {});
    void loadDevices();
  };
  look();
  keepLooking(look, REFRESH_MS);
  return (
    <If when={gateway()}>
      {(now) => {
        const checks = () => [
          { isFine: isRunning(), text: t(isRunning() ? "gateway.runs" : "gateway.stopped") },
          { isFine: now().forwards, text: t(now().forwards ? "gateway.forwards" : "gateway.noForwards") },
          { isFine: now().answers, text: t(now().answers ? "gateway.answers" : "gateway.noAnswer") },
          ...(now().leased
            ? [{ isFine: false, text: t("gateway.leased", { address: now().address, router: now().router }) }]
            : []),
          ...(now().ipv6 ? [{ isFine: false, text: t("gateway.ipv6") }] : []),
          ...(now().wifi ? [{ isFine: false, text: t("gateway.wifi") }] : []),
        ];
        const awake = () => {
          if (!settings().keepAwake) return t("gateway.sleeps");
          return now().plugged ? t("gateway.awake") : t("gateway.onBattery");
        };
        return (
          <>
            <Item>
              <Label kind="title">{t("gateway.status")}</Label>
              <Each of={checks()} key="index">
                {(check) => <Check isFine={check().isFine} text={check().text} />}
              </Each>
            </Item>
            <Item>
              <Row title={t("gateway.keepAwake")} detail={awake()}>
                <Switch
                  testID="keep-awake"
                  accessibilityLabel={t("gateway.keepAwake")}
                  checked={settings().keepAwake}
                  disabled={changing()}
                  onChange={({ checked }) => void setKeepAwake(checked)}
                />
              </Row>
            </Item>
            <If when={now().address}>
              <Item>
                <Row title={t("gateway.setUp")} detail={t("gateway.setUpDetail")} />
                <Value name={t("gateway.ip")} value="" note={t("gateway.keepIp")} />
                <Value name={t("gateway.mask")} value={now().mask} />
                <Value name={t("gateway.router")} value={now().address} />
                <Value name="DNS" value={now().address} note={t("gateway.onlyDns")} />
                <Came />
              </Item>
            </If>
          </>
        );
      }}
    </If>
  );
}

/** Something to type in, which can be copied. */
function Value(props: { name: string; value: string; note?: string }) {
  const copied = signal(false);
  const copy = async () => {
    await Clipboard.writeText(props.value);
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  return (
    <View class="min-h-7 flex-row items-center gap-3">
      <Baseline>
        <Label kind="detail" class="w-32">
          {props.name}
        </Label>
        <If when={props.value}>
          <Label class="tabular-nums select-text">{props.value}</Label>
        </If>
        <Label kind="note" class="flex-1">
          {props.note ?? ""}
        </Label>
      </Baseline>
      <If when={props.value}>
        <Button
          size="sm"
          label={copied() ? t("common.copied") : t("logs.copy")}
          accessibilityLabel={t("gateway.copy", { name: props.name })}
          onPress={copy}
        />
      </If>
    </View>
  );
}

function Came() {
  const text = () => {
    const there = devicesThere();
    if (!there.length) return t("gateway.nobody");
    const names = listed(there.slice(0, NAMED).map(titleOf));
    return t("gateway.came", { devices: counted("device", there.length), names });
  };
  return (
    <View class="flex-row items-center gap-3 border-t border-border pt-3">
      <Label tone={devicesThere().length ? "success" : "muted"} class="flex-1" live>
        {text()}
      </Label>
      <Button testID="see-devices" label={t("gateway.seeDevices")} onPress={showDevices} />
    </View>
  );
}
