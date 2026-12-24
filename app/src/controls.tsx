// The app's buttons.
import { Text } from "nsh";
import { Button, Input } from "nsh/base";

interface ActionProps {
  label: string;
  onPress: () => void;
  disabled?: boolean;
  kind?: "primary" | "plain" | "danger";
  testID?: string;
}

const BOX = { primary: "bg-primary", plain: "bg-secondary", danger: "bg-destructive/10" };
const LABEL = { primary: "text-primary-foreground", plain: "text-secondary-foreground", danger: "text-destructive" };

export function Action(props: ActionProps) {
  const kind = () => props.kind ?? "plain";
  return (
    <Button
      testID={props.testID}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`rounded-md px-3 py-1.5 active:opacity-80 disabled:opacity-50 ${BOX[kind()]}`}
    >
      <Text class={`text-sm ${LABEL[kind()]}`}>{props.label}</Text>
    </Button>
  );
}

/** What a page shows when it has nothing. */
export function Empty(props: { text: string }) {
  return <Text class="p-8 text-center text-sm text-muted-foreground">{props.text}</Text>;
}

export const FIELD = "rounded-md border border-border px-3 py-1.5 text-sm text-foreground";

export function Search(props: { value: string; placeholder: string; onChange: (value: string) => void }) {
  return (
    <Input
      testID="search"
      class={`flex-1 ${FIELD}`}
      placeholder={props.placeholder}
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
    />
  );
}

/** One of a few choices. */
export function Choice(props: { label: string; chosen: boolean; testID?: string; onPress: () => void }) {
  return (
    <Button
      testID={props.testID}
      selected={props.chosen}
      onPress={props.onPress}
      class="group rounded-md px-2 py-1 selected:bg-secondary active:opacity-70"
    >
      <Text class="text-xs text-muted-foreground group-selected:text-foreground">{props.label}</Text>
    </Button>
  );
}
