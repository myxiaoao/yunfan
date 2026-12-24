// The app's buttons.
import { Text } from "nsh";
import { Button } from "nsh/base";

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
