// The setting that lets other devices of the network use the proxy.
import { signal, View } from "nsh";
import { isGateway } from "./gateway";
import { GatewayStatus } from "./GatewayStatus";
import { t } from "./i18n";
import { ProblemOf, Settings } from "./SettingRow";
import { changing, setShare, setShareLogin, settings, type Share } from "./settings";
import { Button } from "./ui/button";
import { confirm, confirmDiscard } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { glide } from "./ui/motion";
import { Select } from "./ui/select";
import { Item, Row } from "./ui/surface";

const SHARES: { value: Share; label: string }[] = [
  {
    value: "off",
    get label() {
      return t("lanGroup.off");
    },
  },
  {
    value: "proxy",
    get label() {
      return t("lanGroup.proxy");
    },
  },
  {
    value: "gateway",
    get label() {
      return t("lanGroup.gateway");
    },
  },
];
const trusted = () => t("lanGroup.trusted");
const forAll = () => t("lanGroup.forAll", { trusted: trusted() });

/** What is typed as the name and the password, while they are put in. */
const login = signal<{ user: string; password: string } | null>(null);
const isTyping = () => login() !== null;

function LoginFields(props: { onDone: () => void }) {
  const now = () => login() ?? { user: "", password: "" };
  onEscape(async () => {
    const isChanged = now().user !== settings().shareUser || now().password !== "";
    if (!isChanged || (await confirmDiscard(t("lanGroup.theLogin")))) props.onDone();
  });
  const save = async () => {
    if (await setShareLogin(now().user, now().password)) props.onDone();
  };
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="login-user"
          class="flex-1"
          accessibilityLabel={t("lanGroup.user")}
          placeholder={t("lanGroup.user")}
          autoFocus
          value={now().user}
          onChange={({ value }) => login.set({ ...now(), user: value })}
          onSubmit={save}
        />
        <TextField
          testID="login-password"
          class="flex-1"
          masked
          accessibilityLabel={t("lanGroup.password")}
          placeholder={settings().shareUser ? t("lanGroup.passwordKeep") : t("lanGroup.password")}
          value={now().password}
          onChange={({ value }) => login.set({ ...now(), password: value })}
          onSubmit={save}
        />
        <Button testID="save-login" variant="primary" label={t("common.save")} busy={changing()} onPress={save} />
      </View>
      <ProblemOf subject="share" />
    </View>
  );
}

async function removeLogin() {
  const goOn = await confirm({
    title: t("lanGroup.askRemove"),
    description: t("lanGroup.askRemoveDetail"),
    action: t("lanGroup.remove"),
  });
  if (goOn) await setShareLogin("", "");
}

export function LanGroup() {
  const flip = () => {
    glide();
    login.set(login() ? null : { user: settings().shareUser, password: "" });
  };
  const share = () => settings().share as Share;
  const detail = () => {
    if (share() === "off") return t("lanGroup.offDetail", { forAll: forAll() });
    const address = settings().addresses.join(t("lanGroup.or"));
    if (!address) return t("lanGroup.noNetwork");
    if (isGateway()) return t("lanGroup.gatewayDetail", { forAll: forAll() });
    const off = share() === "gateway" ? t("lanGroup.gatewayNeedsTun") : "";
    const login = settings().shareUser ? t("lanGroup.needsLogin", { trusted: trusted() }) : forAll();
    return t("lanGroup.proxyDetail", { off, address, port: settings().port ?? "", login });
  };
  return (
    <Settings title="lanGroup.title">
      <Item>
        <Row title={t("lanGroup.devices")} detail={detail()}>
          <Select
            testID="share"
            accessibilityLabel={t("lanGroup.devices")}
            disabled={changing()}
            of={SHARES}
            value={share()}
            onChange={({ value }) => void setShare(value)}
          />
        </Row>
        <If when={isGateway() && !settings().forwarding}>
          <Row title={t("lanGroup.notForwarding")} detail={t("lanGroup.notForwardingDetail")}>
            <Button
              testID="forward"
              label={t("lanGroup.forwardAgain")}
              busy={changing()}
              onPress={() => void setShare("gateway")}
            />
          </Row>
        </If>
        <If when={!isTyping()}>
          <ProblemOf subject="share" />
        </If>
      </Item>
      <If when={isGateway()}>
        <GatewayStatus />
      </If>
      <If when={share() !== "off"}>
        <Item>
          <Row
            title={t("lanGroup.login")}
            detail={
              settings().shareUser ? t("lanGroup.loginOf", { user: settings().shareUser }) : t("lanGroup.noLogin")
            }
          >
            <If when={settings().shareUser}>
              <Button
                testID="clear-login"
                label={t("lanGroup.removeLogin")}
                disabled={changing()}
                onPress={() => void removeLogin()}
              />
            </If>
            <Button
              testID="edit-login"
              label={t("common.edit")}
              expanded={isTyping()}
              disabled={changing()}
              onPress={flip}
            />
          </Row>
          <If when={isTyping()}>
            <LoginFields onDone={flip} />
          </If>
        </Item>
      </If>
    </Settings>
  );
}
