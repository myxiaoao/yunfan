// What happened, across the page, with what to do about it.
import { createMotion, Text, View, type JSX } from "nsh";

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

/** The same over the end of a page, so what it is about stays in its place. The page is `relative`. */
export function FloatingNotice(props: { text: string; children?: JSX.Element }) {
  const motion = createMotion({ enter: "fadeInUp", duration: 200 });
  return (
    <View class="absolute inset-x-0 bottom-4 items-center px-4" style={{ pointerEvents: "box-none", ...motion.style }}>
      <View
        class="max-w-xl flex-row items-center gap-3 rounded-lg border border-border bg-popover px-3 py-2 shadow-lg"
        accessibilityLiveRegion="polite"
      >
        <Text class="shrink text-sm text-popover-foreground">{props.text}</Text>
        {props.children}
      </View>
    </View>
  );
}
