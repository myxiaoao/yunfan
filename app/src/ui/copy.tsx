// A button that copies, and says so for a moment.
import { cleanup, Clipboard, signal } from "nsh";
import { t } from "../i18n";
import { Button, type ButtonProps } from "./button";

const SAID_MS = 1500;

/** `text` gives what to copy as it is pressed. */
export function CopyButton(props: Omit<ButtonProps, "onPress"> & { text: () => string }) {
  const copied = signal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => clearTimeout(timer));
  const copy = async () => {
    await Clipboard.writeText(props.text());
    clearTimeout(timer);
    copied.set(true);
    timer = setTimeout(() => copied.set(false), SAID_MS);
  };
  return (
    <Button
      testID={props.testID}
      variant={props.variant}
      size={props.size}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      label={copied() ? t("common.copied") : props.label}
      onPress={copy}
    />
  );
}
