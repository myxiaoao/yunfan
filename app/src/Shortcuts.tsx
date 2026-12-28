// The keys the window knows, asked for from the menu bar.
import { View } from "nsh";
import { t } from "./i18n";
import { PAGES, setShortcutsShown, shortcutsShown } from "./navigation";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label } from "./ui/label";

const keys = () => [
  ...PAGES.map((p, i) => ({
    what: t("shortcuts.open", { page: p.label }),
    keys: `⌘${i + 1}${p.value === "settings" ? t("shortcuts.or") : ""}`,
  })),
  { what: t("shortcuts.find"), keys: "⌘F" },
  { what: t("shortcuts.sidebar"), keys: "⌃⌘S" },
  { what: t("shortcuts.move"), keys: t("shortcuts.arrows") },
  { what: t("shortcuts.dismiss"), keys: "Esc" },
  { what: t("shortcuts.closeWindow"), keys: "⌘W" },
];

export function Shortcuts() {
  const close = () => setShortcutsShown(false);
  return (
    <Dialog open={shortcutsShown()} accessibilityLabel={t("shortcuts.title")} onClose={close}>
      <Label kind="title">{t("shortcuts.title")}</Label>
      <View class="gap-2">
        <Each of={keys()}>
          {(key) => (
            <View class="flex-row gap-3">
              <Label class="flex-1">{key().what}</Label>
              <Label kind="detail">{key().keys}</Label>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row justify-end">
        <Button testID="close-shortcuts" label={t("common.close")} onPress={close} />
      </View>
    </Dialog>
  );
}
