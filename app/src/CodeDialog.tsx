// The QR code of a node or a subscription, for another device to read.
import { Clipboard, Image, signal, View } from "nsh";
import type { Code } from "app-native";
import { closeCode, shownCode } from "./codes";
import { t } from "./i18n";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";

export function CodeDialog() {
  return (
    <Dialog open={shownCode() !== null} accessibilityLabel={t("codes.title")} onClose={closeCode}>
      <View class="gap-1">
        <Label kind="title">{shownCode()?.title ?? ""}</Label>
        <Label kind="detail">{t("codes.detail")}</Label>
      </View>
      <Problem text={shownCode()?.problem ?? ""} />
      <If when={shownCode()?.code}>
        {(code) => (
          <Image src={code().image} class="size-64 self-center rounded-lg" accessibilityLabel={t("codes.title")} />
        )}
      </If>
      <View class="flex-row justify-end gap-2">
        <If when={shownCode()?.code}>{(code) => <CopyLink of={code()} />}</If>
        <Button testID="close-code" label={t("common.close")} onPress={closeCode} />
      </View>
    </Dialog>
  );
}

function CopyLink(props: { of: Code }) {
  const copied = signal(false);
  const copy = async () => {
    await Clipboard.writeText(props.of.link);
    copied.set(true);
  };
  return <Button testID="copy-link" label={copied() ? t("common.copied") : t("codes.copyLink")} onPress={copy} />;
}
