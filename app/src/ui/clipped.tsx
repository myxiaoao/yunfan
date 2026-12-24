// Text on one line, cut where the room ends. The pointer resting on it shows all of it.
import { Text } from "nsh";
import { Tooltip } from "nsh/base";

export function Clipped(props: { text: string; class?: string }) {
  return (
    <Text
      class={`truncate ${props.class ?? ""}`}
      tooltip={
        <Tooltip
          disabled={!props.text}
          align="start"
          class="max-w-md rounded-md border border-border bg-popover px-2 py-1 shadow-md"
        >
          <Text class="text-xs text-popover-foreground">{props.text}</Text>
        </Tooltip>
      }
    >
      {props.text}
    </Text>
  );
}
