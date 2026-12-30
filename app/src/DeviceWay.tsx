// Where all of what a device sends goes: a choice at the end of its row.
import { View } from "nsh";
import { kindOfWay } from "./groups";
import { t } from "./i18n";
import { targetName, targets } from "./rules";
import { Select } from "./ui/select";
import { WayMark } from "./ui/way";

export function DeviceWay(props: {
  testID: string;
  name: string;
  target: string;
  disabled: boolean;
  onChange: (target: string) => void;
}) {
  // One that goes by the rules says so, as an empty choice would look like a fault.
  const ways = () => [
    { value: "", label: t("devicesView.byRules") },
    ...targets().map((t) => ({ value: t, label: targetName(t) })),
  ];
  return (
    <View class="w-36 flex-row items-center">
      <WayMark of={kindOfWay(props.target)} off={!props.target} />
      <Select
        testID={props.testID}
        accessibilityLabel={t("devicesView.route", { name: props.name })}
        quiet
        disabled={props.disabled}
        of={ways()}
        value={props.target}
        other={targetName(props.target)}
        onChange={({ value }) => props.onChange(value)}
      />
    </View>
  );
}
