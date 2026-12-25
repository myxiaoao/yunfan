// The step a new user is at, with the button that takes it.
import { View, type JSX } from "nsh";
import { groups, isRunning, toggle } from "./kernel";
import { addSubscription } from "./navigation";
import { changing, setSystemProxy, setTun } from "./settings";
import { finishSteps, step } from "./steps";
import { Button } from "./ui/button";
import { Label } from "./ui/label";
import { Empty } from "./ui/layout";
import { Scene } from "./ui/scene";
import { Notice } from "./ui/notice";
import { install, updateNote, updating } from "./updates";

export function NextStep() {
  return (
    <>
      <If when={step() === "install"}>
        <Place text="先下载代理内核 sing-box，约 30 MB。流量由它转发。">
          <View class="items-center gap-2">
            <Button
              testID="step-install"
              variant="primary"
              label="下载并安装"
              busy={updating() === "install"}
              onPress={install}
            />
            <If when={updateNote()}>
              <Label kind="note" class="text-center select-text" live>
                {updateNote()}
              </Label>
            </If>
          </View>
        </Place>
      </If>
      <If when={step() === "subscribe"}>
        <Place text="还没有节点。添加服务商给的订阅链接，或粘贴节点链接。">
          <Button testID="step-subscribe" variant="primary" label="添加订阅…" onPress={addSubscription} />
        </Place>
      </If>
      <If when={step() === "start"}>
        <Place text="启动内核后可以查看和切换节点。">
          <Button testID="start" variant="primary" label="启动" onPress={toggle} />
        </Place>
      </If>
      <If when={step() === "take"}>
        <Place text="还差一步：选择哪些软件走代理。系统代理对多数软件有效；TUN 模式接管整台电脑，需要管理员密码。">
          <View class="flex-row gap-2">
            <Button testID="step-ports" label="只用代理端口" disabled={changing()} onPress={finishSteps} />
            <Button testID="step-tun" label="TUN 模式…" disabled={changing()} onPress={() => void setTun(true)} />
            <Button
              testID="step-system-proxy"
              variant="primary"
              label="系统代理"
              disabled={changing()}
              onPress={() => void setSystemProxy(true)}
            />
          </View>
        </Place>
      </If>
    </>
  );
}

/** The page before there is anything to choose: the boat waits for its sails. */
function Welcome(props: { text: string; children?: JSX.Element }) {
  return (
    <View class="items-center pt-4">
      <Scene size="large" sailing={isRunning()} />
      <Empty text={props.text}>{props.children}</Empty>
    </View>
  );
}

/** In the middle of a page that has nothing else, and above what there is. */
function Place(props: { text: string; children?: JSX.Element }) {
  return (
    <If when={groups().length} else={<Welcome text={props.text}>{props.children}</Welcome>}>
      <Notice text={props.text}>{props.children}</Notice>
    </If>
  );
}
