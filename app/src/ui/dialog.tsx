// A card over the window, and the system's own question.
import { createMotion, effect, type JSX } from "nsh";
import { AlertDialog, Dialog as BaseDialog } from "nsh/base";
import { RISE } from "./motion";

export function Dialog(props: {
  open: boolean;
  accessibilityLabel: string;
  children?: JSX.Element;
  onClose: () => void;
}) {
  const motion = createMotion();
  effect(() => {
    if (props.open) void motion.play(RISE);
  });
  return (
    <BaseDialog
      open={props.open}
      animation="fade"
      accessibilityLabel={props.accessibilityLabel}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-overlay"
      class="m-auto max-h-full w-140 shrink gap-4 rounded-xl border border-border bg-background p-5"
      style={motion.style}
    >
      {props.children}
    </BaseDialog>
  );
}

/** Asks before what was typed is lost; whether it may be. */
export const confirmDiscard = (what: string) =>
  confirm({ title: `放弃对${what}的修改？`, description: "已经填写的内容还没有保存。", action: "放弃修改" });

/** Asks before something that takes other things away; whether to go on. `action` names it. */
export async function confirm(question: { title: string; description: string; action: string }): Promise<boolean> {
  const answer = await AlertDialog.show({
    title: question.title,
    description: question.description,
    actions: [
      { id: "cancel", label: "取消", role: "cancel" },
      { id: "go", label: question.action, role: "destructive" },
    ],
  });
  return answer.action === "go";
}
