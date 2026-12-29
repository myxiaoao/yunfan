// The settings for the keys that work whichever app is in front.
import { cleanup } from "nsh";
import { ACTIONS, globalKeys, keysProblem, nameOf, setKeys, setRecording, taken } from "./global-keys";
import { listed, t } from "./i18n";
import { Settings } from "./SettingRow";
import { KeysField } from "./ui/field";
import { Problem } from "./ui/layout";
import { Item, Row } from "./ui/surface";

export function GlobalKeys() {
  // The page may go while a field has the focus.
  cleanup(() => setRecording(false));
  const problem = () =>
    keysProblem() || (taken().length ? t("globalKeys.taken", { names: listed(taken().map(nameOf)) }) : "");
  return (
    <Settings title="globalKeys.title">
      <Each of={[...ACTIONS]}>
        {(action) => (
          <Item>
            <Row title={nameOf(action())} detail={action() === ACTIONS[0] ? t("globalKeys.detail") : undefined}>
              <KeysField
                testID={`keys-${action()}`}
                accessibilityLabel={nameOf(action())}
                placeholder={t("globalKeys.none")}
                value={globalKeys()[action()] ?? ""}
                onChange={({ value }) => setKeys(action(), value)}
                onFocus={() => setRecording(true)}
                onBlur={() => setRecording(false)}
              />
            </Row>
          </Item>
        )}
      </Each>
      <If when={problem()}>
        <Item>
          <Problem text={problem()} />
        </Item>
      </If>
    </Settings>
  );
}
