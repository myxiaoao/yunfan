// What the last change of the rules did, and taking it back.
import { t } from "./i18n";
import { dismissDone, done, undoChange, undoRemove } from "./rules";
import { Button } from "./ui/button";
import { Toast } from "./ui/notice";

export function DoneNotice() {
  return (
    <If when={done()}>
      {(change) => (
        <Toast text={change().text} onClose={dismissDone}>
          <If when={change().removed}>
            {(key) => <Button testID="undo-remove" label={t("common.undo")} onPress={() => undoRemove(key())} />}
          </If>
          <If when={change().undo}>
            {(undo) => <Button testID="undo-change" label={t("common.undo")} onPress={() => undoChange(undo())} />}
          </If>
          <Button testID="dismiss-done" variant="ghost" label={t("common.close")} onPress={dismissDone} />
        </Toast>
      )}
    </If>
  );
}
