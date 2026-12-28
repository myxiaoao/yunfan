// The poem the app is named after.
import { View } from "nsh";
import { t } from "./i18n";
import { Label } from "./ui/label";

/** `small` is for the end of a page, in its middle. */
export function Verse(props: { small?: boolean }) {
  return (
    <View class={`flex-row flex-wrap items-baseline ${props.small ? "justify-center" : ""}`}>
      <Label kind={props.small ? "note" : "detail"} class="max-w-full pe-1">
        {t("settingsPage.poem1")}
      </Label>
      {/* The system's font leaves no room after a comma at the end. */}
      <Label kind={props.small ? "note" : undefined} tone="strong" class="max-w-full pe-2">
        {t("settingsPage.poem2")}
      </Label>
      <Label kind="note">{t("settingsPage.poet")}</Label>
    </View>
  );
}
