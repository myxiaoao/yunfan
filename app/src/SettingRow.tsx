// A setting in its row, with why changing it failed.
import { cleanup, type JSX } from "nsh";
import { t, type TranslationKey } from "./i18n";
import { dnsProblem, proxyProblem } from "./kernel";
import { settingsGroups } from "./navigation";
import { changing, sayBeside, settingsProblem, type Subject } from "./settings";
import { Switch as BaseSwitch } from "./ui/choice";
import { Problem } from "./ui/layout";
import { Group, Item, Row } from "./ui/surface";

/** Settings under a title, by which a search finds its way there. */
export function Settings(props: { title: TranslationKey; children?: JSX.Element }) {
  cleanup(() => settingsGroups.delete(props.title));
  return (
    <Group title={t(props.title)} ref={(ref) => settingsGroups.set(props.title, ref)}>
      {props.children}
    </Group>
  );
}

/** A setting, and below it why changing it failed. */
export function Setting(props: { of: Subject; title: string; detail?: string; children?: JSX.Element }) {
  return (
    <Item>
      <Row title={props.title} detail={props.detail}>
        {props.children}
      </Row>
      <ProblemOf subject={props.of} />
    </Item>
  );
}

/** Why changing this setting failed. While it is in sight, the top of the page does not say it too. */
export function ProblemOf(props: { subject: Subject }) {
  cleanup(sayBeside(props.subject));
  const text = () => {
    const problem = settingsProblem();
    if (problem?.of === props.subject) return problem.text;
    if (props.subject === "public-dns") return dnsProblem();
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
