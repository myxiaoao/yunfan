// A card over the window.
import type { JSX } from "nsh";
import { Dialog as BaseDialog } from "nsh/base";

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
