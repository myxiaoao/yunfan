// The first row of a page, and under it what went wrong or changed without being asked.
import { Storage, View, type JSX } from "nsh";
import type { Lost } from "app-native";
import {
  away,
  dismissLost,
  failure,
  failureProblem,
  leave,
  leaving,
  lost,
  returnTo,
  type Away,
  type Failure,
} from "./health";
import {
  advice,
  asksRouter,
  dismissFailed,
  failed,
  proxyProblem,
  proxyTaken,
  status,
  takenPort,
  toggle,
} from "./kernel";
import { targetName } from "./names";
import { openPage, openSettings, page, settingsSection } from "./navigation";
import { checkNetwork } from "./network";
import { changing, dismissProblem, setPublicDns, setSystemProxy, settings, settingsProblem } from "./settings";
import { state } from "./state";
import { Button } from "./ui/button";
import { Notice } from "./ui/notice";
import { Toolbar } from "./ui/title-bar";

export function PageBar(props: { narrow?: boolean; children?: JSX.Element }) {
  return (
    <View>
      <Toolbar narrow={props.narrow}>{props.children}</Toolbar>
      <If when={reason()}>{(text) => <KernelNotice reason={text()} />}</If>
      <If when={failed()}>
        {(f) => (
          <View class="px-4 pb-3">
            <Notice tone="danger" text={f().what} detail={f().reason}>
              <Button testID="dismiss-failed" label="关闭" onPress={dismissFailed} />
            </Notice>
          </View>
        )}
      </If>
      <If when={takerProblem()}>
        {(text) => (
          <View class="px-4 pb-3">
            <Notice tone="danger" text="设置没有生效" detail={text()}>
              <Button testID="dismiss-problem" label="关闭" onPress={dismissProblem} />
            </Notice>
          </View>
        )}
      </If>
      <If when={isSaidBelow() ? "" : proxyProblem()}>
        {(text) => (
          <View class="px-4 pb-3">
            <Notice tone="danger" text="系统代理没有生效" detail={text()}>
              <Button
                testID="retry-proxy"
                label="重试"
                busy={changing()}
                onPress={() => void setSystemProxy(settings().systemProxy)}
              />
            </Notice>
          </View>
        )}
      </If>
      <If when={proxyTaken() && !settings().tun}>
        <View class="px-4 pb-3">
          <Notice tone="danger" text="系统代理被其他软件或系统设置改掉了，软件现在不经过云帆。">
            <Button
              testID="take-proxy-back"
              label="重新设置"
              busy={changing()}
              onPress={() => void setSystemProxy(true)}
            />
          </Notice>
        </View>
      </If>
      <If when={asksRouter() && !keepsRouter() && !isSaidBelow()}>
        <View class="px-4 pb-3">
          <Notice text="系统 DNS 是路由器，域名查询会绕过云帆。可以在 TUN 运行期间改用公共 DNS，停止后恢复。">
            <Button testID="keep-router-dns" label="不再提醒" onPress={keepRouter} />
            <Button
              testID="use-public-dns"
              label="改用公共 DNS"
              busy={changing()}
              onPress={() => void setPublicDns(true)}
            />
          </Notice>
        </View>
      </If>
      <If when={failure()}>{(f) => <NodeNotice of={f()} />}</If>
      <If when={lost().length}>
        <View class="px-4 pb-3">
          <Notice text={lost().map(lostText).join("")}>
            <If when={page() !== "nodes"}>
              <Button testID="choose-other-node" label="选择节点" onPress={() => openPage("nodes")} />
            </If>
            <Button testID="dismiss-lost" label="知道了" onPress={dismissLost} />
          </Notice>
        </View>
      </If>
      <Each of={away()} key={(a: Away) => a.node}>
        {(left) => <AwayNotice of={left()} />}
      </Each>
    </View>
  );
}

/** Where it is stored that the user leaves the DNS server as it is. */
const KEEPS_ROUTER = "dns.keeps-router";
/** Not asked before this is read. */
const [keepsRouter, setKeepsRouter] = state(true);
void Storage.getItem(KEEPS_ROUTER).then(
  (stored) => setKeepsRouter(stored != null),
  () => {},
);

function keepRouter() {
  setKeepsRouter(true);
  Storage.setItem(KEEPS_ROUTER, "1").catch(() => {});
}

/** Why the kernel does not run, when it should. */
function reason(): string {
  const now = status();
  return now.kind === "failed" ? now.reason : "";
}

/** Whether the settings in sight say what is wrong with the switches of the sidebar beside their own. */
const isSaidBelow = () => page() === "settings" && settingsSection() === "network";

/** What went wrong as the user turned a switch of the sidebar. */
function takerProblem(): string {
  const problem = settingsProblem();
  return problem && !isSaidBelow() && ["tun", "system-proxy"].includes(problem.of) ? problem.text : "";
}

function KernelNotice(props: { reason: string }) {
  const port = () => takenPort(props.reason);
  // Another port than the main one is one of those that the user added.
  const changePort = () => openSettings(port() && port() !== settings().port ? "sharing" : "network");
  return (
    <View class="px-4 pb-3">
      <Notice tone="danger" text={`内核没有运行。${advice(props.reason)}`} detail={props.reason}>
        <If when={port() !== null} else={<Button testID="see-log" label="查看日志" onPress={() => openPage("logs")} />}>
          <Button testID="change-port" label="修改端口" onPress={changePort} />
        </If>
        <Button testID="retry" label="重试" onPress={toggle} />
      </Notice>
    </View>
  );
}

const lostText = (l: Lost) => `${l.group} 选的节点 ${l.node} 已不在订阅里，现在改用 ${targetName(l.now)}。`;

/** Says which node was left without asking. */
function AwayNotice(props: { of: Away }) {
  const automatic = () => [...new Set(props.of.switches.map((s) => s.to))].join("、");
  return (
    <View class="px-4 pb-3">
      <Notice text={`节点 ${props.of.node} 没有响应，已自动改用 ${automatic()}，恢复后会切回来。`}>
        <Button testID="return-to-node" label="现在切回" onPress={() => returnTo(props.of.node)} />
      </Notice>
    </View>
  );
}

/** Says which node does not answer, and offers the automatic group. */
function NodeNotice(props: { of: Failure }) {
  return (
    <View class="px-4 pb-3">
      <Notice
        tone="danger"
        text={`节点 ${props.of.node} 没有响应。`}
        detail={failureProblem() ? `切换失败：${failureProblem()}` : undefined}
      >
        <Button testID="check-node" label="检查网络…" onPress={checkNetwork} />
        <If when={props.of.substitute}>
          {(substitute) => (
            <Button testID="leave-node" label={`切换到 ${substitute()}`} busy={leaving()} onPress={leave} />
          )}
        </If>
        <If when={!props.of.substitute && page() !== "nodes"}>
          <Button testID="choose-other" label="选择节点" onPress={() => openPage("nodes")} />
        </If>
      </Notice>
    </View>
  );
}
