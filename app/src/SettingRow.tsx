// A setting in its row, with why changing it failed.
import type { JSX } from "nsh";
import { proxyProblem } from "./kernel";
import { changing, settingsProblem, type Subject } from "./settings";
import { Switch as BaseSwitch } from "./ui/choice";
import { Problem } from "./ui/layout";
import { Item, Row } from "./ui/surface";

/** A setting, and below it why changing it failed. */
export function Setting(props: { of: Subject; title: string; detail: string; children?: JSX.Element }) {
  return (
    <Item>
      <Row title={props.title} detail={props.detail}>
        {props.children}
      </Row>
      <ProblemOf subject={props.of} />
    </Item>
  );
}

export function ProblemOf(props: { subject: Subject }) {
  const text = () => {
    const problem = settingsProblem();
    if (problem?.of === props.subject) return problem.text;
    return props.subject === "system-proxy" ? proxyProblem() : "";
  };
  return <Problem text={text()} />;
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
