// What to send along with the report of a problem, shown before it is copied.
import { resource, View } from "nsh";
import { Settings } from "app-native";
import { t } from "./i18n";
import { message } from "./kernel";
import { reportShown, setReportShown } from "./navigation";
import { Button } from "./ui/button";
import { CopyButton } from "./ui/copy";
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
        <CopyButton
          testID="copy-report"
          variant="primary"
          label={t("logs.copy")}
          disabled={!text()}
          text={() => text() ?? ""}
        />
        <Button testID="close-report" label={t("common.close")} onPress={props.onClose} />
      </View>
    </>
  );
}
