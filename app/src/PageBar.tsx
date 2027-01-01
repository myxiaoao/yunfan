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
import { listed, t } from "./i18n";
import {
  advice,
  asksRouter,
  dismissFailed,
  dnsProblem,
  failed,
  proxyProblem,
  proxyTaken,
  status,
  takenPort,
  toggle,
} from "./kernel";
import { targetName } from "./names";
import { openPage, openSettings, page } from "./navigation";
import { checkNetwork } from "./network";
import {
  changing,
  dismissProblem,
  isSaidBeside,
  problemElsewhere,
  setPublicDns,
  setSystemProxy,
  settings,
} from "./settings";
import { state } from "./state";
import { Button } from "./ui/button";
import { Notice } from "./ui/notice";
import { Toolbar } from "./ui/title-bar";

/** `about` stands beside the title, `below` in a row under it, and what it holds at the end of the first row. */
export function PageBar(props: {
  title: string;
  about?: string;
  narrow?: boolean;
  below?: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <View>
      <Toolbar title={props.title} about={props.about} narrow={props.narrow} below={props.below}>
        {props.children}
      </Toolbar>
      <View class={props.narrow ? "mx-auto w-full max-w-4xl" : ""}>
        <If when={reason()}>{(text) => <KernelNotice reason={text()} />}</If>
        <If when={failed()}>
          {(f) => (
            <View class="px-4 pb-3">
              <Notice tone="danger" text={f().what} detail={f().reason}>
                <Button testID="dismiss-failed" label={t("common.close")} onPress={dismissFailed} />
              </Notice>
            </View>
          )}
        </If>
        <If when={problemElsewhere()}>
          {(text) => (
            <View class="px-4 pb-3">
              <Notice tone="danger" text={t("pageBar.settingFailed")} detail={text()}>
                <Button testID="dismiss-problem" label={t("common.close")} onPress={dismissProblem} />
              </Notice>
            </View>
          )}
        </If>
        <If when={isSaidBeside("system-proxy") ? "" : proxyProblem()}>
          {(text) => (
            <View class="px-4 pb-3">
              <Notice tone="danger" text={t("pageBar.proxyFailed")} detail={text()}>
                <Button
                  testID="retry-proxy"
                  label={t("common.retry")}
                  busy={changing()}
                  onPress={() => void setSystemProxy(settings().systemProxy)}
                />
              </Notice>
            </View>
          )}
        </If>
        <If when={isSaidBeside("public-dns") ? "" : dnsProblem()}>
          {(text) => (
            <View class="px-4 pb-3">
              <Notice tone="danger" text={t("kernel.dnsFailed")} detail={text()}>
                <Button
                  testID="retry-dns"
                  label={t("common.retry")}
                  busy={changing()}
                  onPress={() => void setPublicDns(settings().publicDns)}
                />
              </Notice>
            </View>
          )}
        </If>
        <If when={proxyTaken() && !settings().tun}>
          <View class="px-4 pb-3">
            <Notice tone="danger" text={t("pageBar.proxyTaken")}>
              <Button
                testID="take-proxy-back"
                label={t("pageBar.setAgain")}
                busy={changing()}
                onPress={() => void setSystemProxy(true)}
              />
            </Notice>
          </View>
        </If>
        <If when={asksRouter() && !dnsProblem() && !keepsRouter() && !isSaidBeside("public-dns")}>
          <View class="px-4 pb-3">
            <Notice text={t("pageBar.asksRouter")}>
              <Button testID="keep-router-dns" label={t("pageBar.dontRemind")} onPress={keepRouter} />
              <Button
                testID="use-public-dns"
                label={t("pageBar.usePublicDns")}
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
                <Button testID="choose-other-node" label={t("pageBar.chooseNode")} onPress={() => openPage("nodes")} />
              </If>
              <Button testID="dismiss-lost" label={t("pageBar.gotIt")} onPress={dismissLost} />
            </Notice>
          </View>
        </If>
        <Each of={away()} key={(a: Away) => a.node}>
          {(left) => <AwayNotice of={left()} />}
        </Each>
      </View>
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

function KernelNotice(props: { reason: string }) {
  const port = () => takenPort(props.reason);
  // Another port than the main one is one of those that the user added.
  const changePort = () => openSettings(port() && port() !== settings().port ? "sharing" : "network");
  return (
    <View class="px-4 pb-3">
      <Notice tone="danger" text={t("pageBar.notRunning", { advice: advice(props.reason) })} detail={props.reason}>
        <If
          when={port() !== null}
          else={<Button testID="see-log" label={t("pageBar.seeLog")} onPress={() => openPage("logs")} />}
        >
          <Button testID="change-port" label={t("pageBar.changePort")} onPress={changePort} />
        </If>
        <Button testID="retry" label={t("common.retry")} onPress={toggle} />
      </Notice>
    </View>
  );
}

const lostText = (l: Lost) => t("pageBar.lost", { group: l.group, node: l.node, now: targetName(l.now) });

/** Says which node was left without asking. */
function AwayNotice(props: { of: Away }) {
  const automatic = () => listed([...new Set(props.of.switches.map((s) => s.to))]);
  return (
    <View class="px-4 pb-3">
      <Notice text={t("pageBar.switched", { node: props.of.node, now: automatic() })}>
        <Button testID="return-to-node" label={t("pageBar.returnNow")} onPress={() => returnTo(props.of.node)} />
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
        text={t("pageBar.failed", { node: props.of.node })}
        detail={failureProblem() ? t("pageBar.switchFailed", { reason: failureProblem() }) : undefined}
      >
        <Button testID="check-node" label={t("pageBar.check")} onPress={checkNetwork} />
        <If when={props.of.substitute}>
          {(substitute) => (
            <Button
              testID="leave-node"
              label={t("pageBar.switchTo", { name: substitute() })}
              busy={leaving()}
              onPress={leave}
            />
          )}
        </If>
        <If when={!props.of.substitute && page() !== "nodes"}>
          <Button testID="choose-other" label={t("pageBar.chooseNode")} onPress={() => openPage("nodes")} />
        </If>
      </Notice>
    </View>
  );
}
