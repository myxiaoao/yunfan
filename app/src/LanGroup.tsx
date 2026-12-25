// The setting that lets other devices of the network use the proxy.
import { ProblemOf } from "./SettingRow";
import { changing, setShare, settings, type Share } from "./settings";
import { Button } from "./ui/button";
import { Select } from "./ui/select";
import { Group, Item, Row } from "./ui/surface";

const SHARES: { value: Share; label: string }[] = [
  { value: "off", label: "关闭" },
  { value: "proxy", label: "共享代理端口" },
  { value: "gateway", label: "作为网关" },
];
const FOR_ALL = "同一网络的任何设备都能使用，只在可信的网络开启。";

export function LanGroup() {
  const share = () => settings().share as Share;
  const isGateway = () => share() === "gateway" && settings().tun;
  const detail = () => {
    if (share() === "off") return "让手机、电视、游戏机使用这台电脑的代理。";
    const address = settings().addresses.join(" 或 ");
    if (!address) return "这台电脑没有连接局域网，连接后自动开放。";
    if (isGateway())
      return `在其他设备上手动设置 IP，把网关和 DNS 都设为 ${address}，它们的全部流量按这里的规则走。电脑睡眠或内核停止时，它们会断网。${FOR_ALL}`;
    const off = share() === "gateway" ? "TUN 模式已关闭，暂时不能作为网关。" : "";
    return `${off}在其他设备上把 HTTP 或 SOCKS5 代理设为 ${address}，端口 ${settings().port}。${FOR_ALL}`;
  };
  return (
    <Group>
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
        <ProblemOf subject="share" />
      </Item>
    </Group>
  );
}
