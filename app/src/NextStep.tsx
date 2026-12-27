// The step a new user is at, with the button that takes it.
import { View, type JSX } from "nsh";
import { t } from "./i18n";
import { groups, isRunning, toggle } from "./kernel";
import { addSubscription } from "./navigation";
import { changing, setSystemProxy, setTun } from "./settings";
import { finishSteps, step } from "./steps";
import { Button } from "./ui/button";
import { Label } from "./ui/label";
import { Empty } from "./ui/layout";
import { Steps } from "./ui/steps";
import { Scene } from "./ui/scene";
import { Notice } from "./ui/notice";
import { Card } from "./ui/surface";
import { install, updateNote, updating } from "./updates";

export function NextStep() {
  return (
    <>
      <If when={step() === "install"}>
        <Place text={t("nextStep.kernel")}>
          <View class="items-center gap-2">
            <Button
              testID="step-install"
              variant="primary"
              label={t("nextStep.install")}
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
        <Place text={t("nextStep.nodes")}>
          <Button
            testID="step-subscribe"
            variant="primary"
            label={t("nextStep.addSubscription")}
            onPress={addSubscription}
          />
        </Place>
      </If>
      <If when={step() === "start"}>
        <Place text={t("nextStep.start")}>
          <Button testID="start" variant="primary" label={t("common.start")} onPress={toggle} />
        </Place>
      </If>
      <If when={step() === "take"}>
        <Place text={t("nextStep.capture")}>
          <View class="flex-row gap-2">
            <Button testID="step-ports" label={t("nextStep.portOnly")} disabled={changing()} onPress={finishSteps} />
            <Button
              testID="step-tun"
              label={t("nextStep.tun")}
              disabled={changing()}
              onPress={() => void setTun(true)}
            />
            <Button
              testID="step-system-proxy"
              variant="primary"
              label={t("nextStep.systemProxy")}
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
  const at = () => ["install", "subscribe", "start"].indexOf(step() ?? "start");
  const names = () =>
    [t("nextStep.stepKernel"), t("nextStep.stepNodes"), t("nextStep.stepStart")].map((name, i) => ({
      name,
      accessibilityLabel:
        i < at() ? t("nextStep.done", { step: name }) : i === at() ? t("nextStep.current", { step: name }) : name,
    }));
  return (
    <View class="items-center pt-4">
      {/* The clouds go over into it. */}
      <Card class="w-full max-w-md">
        <Scene size="large" sailing={isRunning()} />
        <View class="pt-4">
          <Steps of={names()} at={at()} />
        </View>
        <Empty text={props.text}>{props.children}</Empty>
      </Card>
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
