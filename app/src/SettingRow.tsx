// A setting in its row, with why changing it failed.
import { View, type JSX } from "nsh";
import { proxyProblem } from "./kernel";
import { changing, settingsProblem, type Subject } from "./settings";
import { Switch as BaseSwitch } from "./ui/choice";
import { Problem, Row } from "./ui/layout";

/** A setting, and below it why changing it failed. */
export function Setting(props: { of: Subject; title: string; detail: string; children?: JSX.Element }) {
  return (
    <View class="gap-1">
      <Row title={props.title} detail={props.detail}>
        {props.children}
      </Row>
      <ProblemOf subject={props.of} />
    </View>
  );
}

export function ProblemOf(props: { subject: Subject }) {
  const text = () => {
    const problem = settingsProblem();
    if (problem?.of === props.subject) return problem.text;
    return props.subject === "system-proxy" ? proxyProblem() : "";
  };
  return (
    <If when={text()}>
      <View class="px-3">
        <Problem text={text()} />
      </View>
    </If>
  );
}

export function Switch(props: { id: string; label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <BaseSwitch
      testID={props.id}
      accessibilityLabel={props.label}
      checked={props.on}
      disabled={changing()}
      onChange={({ checked }) => props.onChange(checked)}
    />
  );
}
