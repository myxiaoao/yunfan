// The setting that lets other devices of the network use the proxy.
import { signal, View } from "nsh";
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
  { value: "off", label: "关闭" },
  { value: "proxy", label: "共享代理端口" },
  { value: "gateway", label: "作为网关（实验）" },
];
const TRUSTED = "只在可信的网络开启。";
const FOR_ALL = `同一网络的任何设备都能使用，${TRUSTED}`;

/** What is typed as the name and the password, while they are put in. */
const login = signal<{ user: string; password: string } | null>(null);
const isTyping = () => login() !== null;

function LoginFields(props: { onDone: () => void }) {
  const now = () => login() ?? { user: "", password: "" };
  onEscape(async () => {
    const isChanged = now().user !== settings().shareUser || now().password !== "";
    if (!isChanged || (await confirmDiscard("代理密码"))) props.onDone();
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
          accessibilityLabel="用户名"
          placeholder="用户名"
          autoFocus
          value={now().user}
          onChange={({ value }) => login.set({ ...now(), user: value })}
          onSubmit={save}
        />
        <TextField
          testID="login-password"
          class="flex-1"
          masked
          accessibilityLabel="密码"
          placeholder={settings().shareUser ? "密码，留空不修改" : "密码"}
          value={now().password}
          onChange={({ value }) => login.set({ ...now(), password: value })}
          onSubmit={save}
        />
        <Button testID="save-login" variant="primary" label="保存" busy={changing()} onPress={save} />
      </View>
      <ProblemOf subject="share" />
    </View>
  );
}

async function removeLogin() {
  const goOn = await confirm({
    title: "移除代理密码？",
    description: "同一网络的任何设备都能使用这台电脑的代理。",
    action: "移除",
  });
  if (goOn) await setShareLogin("", "");
}

export function LanGroup() {
  const flip = () => {
    glide();
    login.set(login() ? null : { user: settings().shareUser, password: "" });
  };
  const share = () => settings().share as Share;
  const isGateway = () => share() === "gateway" && settings().tun;
  const detail = () => {
    if (share() === "off") return `让手机、电视、游戏机使用这台电脑的代理。开启后，${FOR_ALL}`;
    const address = settings().addresses.join(" 或 ");
    if (!address) return "这台电脑没有连接局域网，连接后自动开放。";
    if (isGateway())
      return `在其他设备上手动设置 IP，把网关和 DNS 都设为 ${address}，它们的全部流量按这里的规则走。电脑睡眠或内核停止时，它们会断网。${FOR_ALL}`;
    const off = share() === "gateway" ? "TUN 模式已关闭，暂时不能作为网关。" : "";
    return `${off}在其他设备上把 HTTP 或 SOCKS5 代理设为 ${address}，端口 ${settings().port}。${settings().shareUser ? `需要用户名和密码，${TRUSTED}` : FOR_ALL}`;
  };
  return (
    <Settings title="给其他设备">
      <Item>
        <Row title="局域网设备" detail={detail()}>
          <Select
            testID="share"
            accessibilityLabel="局域网设备"
            disabled={changing()}
            of={SHARES}
            value={share()}
            onChange={({ value }) => void setShare(value)}
          />
        </Row>
        <If when={isGateway() && !settings().forwarding}>
          <Row title="系统没有转发流量" detail="电脑重启后系统会关闭转发，其他设备暂时不能上网。">
            <Button testID="forward" label="重新开启…" busy={changing()} onPress={() => void setShare("gateway")} />
          </Row>
        </If>
        <If when={!isTyping()}>
          <ProblemOf subject="share" />
        </If>
      </Item>
      <If when={share() !== "off"}>
        <Item>
          <Row
            title="代理密码"
            detail={
              settings().shareUser
                ? `用户名 ${settings().shareUser}。这台电脑自己的软件不需要密码，用网关的设备也不会被询问。`
                : "没有密码。可以要求其他设备使用代理时填写用户名和密码。"
            }
          >
            <If when={settings().shareUser}>
              <Button testID="clear-login" label="移除密码…" disabled={changing()} onPress={() => void removeLogin()} />
            </If>
            <Button testID="edit-login" label="修改…" expanded={isTyping()} disabled={changing()} onPress={flip} />
          </Row>
          <If when={isTyping()}>
            <LoginFields onDone={flip} />
          </If>
        </Item>
      </If>
    </Settings>
  );
}
