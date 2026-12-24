// What the last change of the rules did, and taking it back.
import { dismissDone, done, undoRemove } from "./rules";
import { Button } from "./ui/button";
import { FloatingNotice } from "./ui/notice";

export function DoneNotice() {
  return (
    <If when={done()}>
      {(change) => (
        <FloatingNotice text={change().text}>
          <If when={change().removed}>
            {(key) => <Button testID="undo-remove" label="撤销" onPress={() => undoRemove(key())} />}
          </If>
          <Button testID="dismiss-done" variant="ghost" label="关闭" onPress={dismissDone} />
        </FloatingNotice>
      )}
    </If>
  );
}
