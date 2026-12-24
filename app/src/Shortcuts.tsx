// The keys the window knows, asked for from the menu bar.
import { View } from "nsh";
import { PAGES, setShortcutsShown, shortcutsShown } from "./navigation";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label } from "./ui/label";

const KEYS = [
  ...PAGES.map((p, i) => ({
    what: `打开“${p.label}”`,
    keys: `⌘${i + 1}${p.value === "settings" ? " 或 ⌘," : ""}`,
  })),
  { what: "查找", keys: "⌘F" },
  { what: "在一组选项中移动", keys: "方向键" },
  { what: "关闭编辑框、对话框或菜单", keys: "Esc" },
  { what: "关闭窗口", keys: "⌘W" },
];

export function Shortcuts() {
  const close = () => setShortcutsShown(false);
  return (
    <Dialog open={shortcutsShown()} accessibilityLabel="键盘快捷键" onClose={close}>
      <Label kind="title">键盘快捷键</Label>
      <View class="gap-2">
        <Each of={KEYS}>
          {(key) => (
            <View class="flex-row gap-3">
              <Label class="flex-1">{key().what}</Label>
              <Label kind="detail">{key().keys}</Label>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row justify-end">
        <Button testID="close-shortcuts" label="关闭" onPress={close} />
      </View>
    </Dialog>
  );
}
