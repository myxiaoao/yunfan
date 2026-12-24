// What happened, across the page, with what to do about it.
import { Text, View, type JSX } from "nsh";

const SURFACE = { neutral: "bg-muted", danger: "bg-destructive/10" };
const LABEL = { neutral: "text-foreground", danger: "text-destructive" };

export function Notice(props: { text: string; detail?: string; tone?: keyof typeof SURFACE; children?: JSX.Element }) {
  const tone = () => props.tone ?? "neutral";
  return (
    <View
      class={`flex-row items-center gap-2 rounded-lg border border-border px-3 py-2 ${SURFACE[tone()]}`}
      accessibilityLiveRegion="polite"
    >
      <View class="flex-1 gap-0.5">
        <Text class={`text-sm ${LABEL[tone()]}`}>{props.text}</Text>
        <If when={props.detail}>
          {(detail) => <Text class="text-xs text-muted-foreground select-text">{detail()}</Text>}
        </If>
      </View>
      {props.children}
    </View>
  );
}
