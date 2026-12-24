// The app's buttons.
import { Text, View, type JSX } from "nsh";
import { Button, Input, Switch } from "nsh/base";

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

/** Opens a menu of choices. */
export function MenuButton(props: { label: string; disabled?: boolean; testID?: string; onPress: () => void }) {
  return (
    <Button
      testID={props.testID}
      disabled={props.disabled}
      onPress={props.onPress}
      class="rounded-md bg-secondary px-3 py-1.5 active:opacity-70 disabled:opacity-50"
    >
      <Text class="text-sm text-secondary-foreground">{`${props.label} ▾`}</Text>
    </Button>
  );
}

/** A setting: what it is, and its control at the end. */
export function Row(props: { title: string; detail?: string; children?: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-4 rounded-lg border border-border p-3">
      <View class="flex-1 gap-1">
        <Text class="font-medium text-foreground">{props.title}</Text>
        <If when={!!props.detail}>
          <Text class="text-sm text-muted-foreground">{props.detail}</Text>
        </If>
      </View>
      {props.children}
    </View>
  );
}

export function Toggle(props: {
  id: string;
  label: string;
  on: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <Switch
      testID={props.id}
      accessibilityLabel={props.label}
      checked={props.on}
      disabled={props.disabled}
      onChange={({ checked }) => props.onChange(checked)}
      trackClass="w-9 rounded-full bg-muted p-0.5 transition-colors checked:bg-primary"
      thumbClass="size-4 rounded-full bg-background shadow-sm transition-transform checked:translate-x-4"
    />
  );
}
