// What to send along with the report of a problem, shown before it is copied.
import { Clipboard, resource, signal, View } from "nsh";
import { Settings } from "app-native";
import { t } from "./i18n";
import { message } from "./kernel";
import { reportShown, setReportShown } from "./navigation";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label } from "./ui/label";
import { Tall } from "./ui/layout";

export function ReportDialog() {
  const close = () => setReportShown(false);
  return (
    <Dialog open={reportShown()} accessibilityLabel={t("report.title")} onClose={close}>
      <If when={reportShown()}>
        <Report onClose={close} />
      </If>
    </Dialog>
  );
}

function Report(props: { onClose: () => void }) {
  const text = resource(() => Settings.report().catch((e) => message(e)));
  const copied = signal(false);
  const copy = async () => {
    await Clipboard.writeText(text() ?? "");
    copied.set(true);
  };
  return (
    <>
      <View class="gap-1">
        <Label kind="title">{t("report.title")}</Label>
        <Label kind="detail">{t("report.detail")}</Label>
      </View>
      <Tall>
        <Label kind="note" tone="strong" class="select-text">
          {text() ?? t("report.reading")}
        </Label>
      </Tall>
      <View class="flex-row justify-end gap-2">
        <Button
          testID="copy-report"
          variant="primary"
          label={copied() ? t("common.copied") : t("logs.copy")}
          disabled={!text()}
          onPress={copy}
        />
        <Button testID="close-report" label={t("common.close")} onPress={props.onClose} />
      </View>
    </>
  );
}
