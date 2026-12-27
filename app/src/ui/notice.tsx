// What happened, across the page or over its end, with what to do about it.
import { createMotion, View, type JSX } from "nsh";
import { Toast as BaseToast } from "nsh/base";
import { Icon } from "./icon";
import { Label } from "./label";
import { ARRIVE } from "./motion";

const SURFACE = { neutral: "bg-background/60", danger: "bg-alert" };

export function Notice(props: { text: string; detail?: string; tone?: keyof typeof SURFACE; children?: JSX.Element }) {
  const tone = () => props.tone ?? "neutral";
  const motion = createMotion({ enter: ARRIVE });
  return (
    <View
      class={`flex-row items-center gap-2 rounded-lg border border-border px-4 py-2 ${SURFACE[tone()]}`}
      style={motion.style}
      accessibilityLiveRegion="polite"
    >
      <View class="flex-1 gap-0.5">
        <Label tone={tone() === "danger" ? "danger" : undefined}>{props.text}</Label>
        <If when={props.detail}>
          {(detail) => (
            <Label kind="note" class="select-text">
              {detail()}
            </Label>
          )}
        </If>
      </View>
      {props.children}
    </View>
  );
}

/** What was done, over the end of a page, so what it is about stays in its place. */
export function Toast(props: { text: string; children?: JSX.Element; onClose: () => void }) {
  return (
    <View class="absolute inset-x-0 bottom-4 items-end px-4" style={{ pointerEvents: "box-none" }}>
      <BaseToast
        role="status"
        accessibilityLabel={props.text}
        onDismissRequest={props.onClose}
        startingClass="translate-y-4 opacity-0"
        class="max-w-xl flex-row items-center gap-3 rounded-lg border border-border bg-popover px-3 py-2 shadow-lg transition duration-240 ease-out motion-reduce:transition-none"
      >
        <Label tone="onPopup" class="shrink">
          {props.text}
        </Label>
        {props.children}
      </BaseToast>
    </View>
  );
}

/** One of several things something needs: whether it is there, and what to do when it is not. */
export function Check(props: { isFine: boolean; text: string }) {
  return (
    <View class="flex-row items-start gap-2">
      <View class="h-5 w-4 items-center justify-center">
        <If when={props.isFine} else={<View class="size-1.5 rounded-full bg-warning" />}>
          <Icon name="check" size="sm" class="tint-success" />
        </If>
      </View>
      <Label kind="detail" class="flex-1">
        {props.text}
      </Label>
    </View>
  );
}
