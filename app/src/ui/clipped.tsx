// Text on one line, cut where the room ends, and the hint the pointer resting on something shows.
import { Text } from "nsh";
import { Tooltip } from "nsh/base";
import { Label, labelClass, type LabelLook } from "./label";

/** What the pointer resting on a view shows: its `tooltip`. */
export function Hint(props: { text: string }) {
  return (
    <Tooltip
      disabled={!props.text}
      align="start"
      class="max-w-md rounded-md border border-border bg-popover px-2 py-1 shadow-lg"
    >
      {/* A text that is cut has its hint on one line too, unless that is taken back. */}
      <Label kind="note" tone="onPopup" class="whitespace-normal">
        {props.text}
      </Label>
    </Tooltip>
  );
}

/** The pointer resting on it shows all of it, or `detail`. */
export function Clipped(props: LabelLook & { text: string; detail?: string; testID?: string }) {
  return (
    <Text
      testID={props.testID}
      class={`${labelClass(props)} truncate`}
      tooltip={<Hint text={props.detail ?? props.text} />}
    >
      {props.text}
    </Text>
  );
}
