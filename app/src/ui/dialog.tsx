// A card over the window, and the system's own question.
import type { JSX } from "nsh";
import { AlertDialog, Dialog as BaseDialog } from "nsh/base";

export function Dialog(props: {
  open: boolean;
  accessibilityLabel: string;
  children?: JSX.Element;
  onClose: () => void;
}) {
  return (
    <BaseDialog
      open={props.open}
      accessibilityLabel={props.accessibilityLabel}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-overlay"
      class="m-auto max-h-full w-140 shrink gap-2 rounded-xl border border-border bg-background p-5"
    >
      {props.children}
    </BaseDialog>
  );
}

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
