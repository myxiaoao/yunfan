// The first row of a page, and under it what went wrong or changed without being asked.
import { View, type JSX } from "nsh";
import { away, failure, failureProblem, leave, leaving, returnTo, type Away, type Failure } from "./health";
import { advice, dismissFailed, failed, status, toggle } from "./kernel";
import { openPage } from "./navigation";
import { checkNetwork } from "./network";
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
      <If when={failure()}>{(f) => <NodeNotice of={f()} />}</If>
      <Each of={away()} key={(a: Away) => a.node}>
        {(left) => <AwayNotice of={left()} />}
      </Each>
    </View>
  );
}

/** Why the kernel does not run, when it should. */
function reason(): string {
  const now = status();
  return now.kind === "failed" ? now.reason : "";
}

function KernelNotice(props: { reason: string }) {
  return (
    <View class="px-4 pb-3">
      <Notice tone="danger" text={`内核没有运行。${advice(props.reason)}`} detail={props.reason}>
        <Button testID="see-log" label="查看日志" onPress={() => openPage("logs")} />
        <Button testID="retry" label="重试" onPress={toggle} />
      </Notice>
    </View>
  );
}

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
      </Notice>
    </View>
  );
}
