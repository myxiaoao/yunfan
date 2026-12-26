// The setting that brings in the config of another program.
import { signal, View } from "nsh";
import { FileDialog } from "nsh/desktop";
import { t } from "./i18n";
import { importing, importOwner, importProblem, look } from "./imports";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Problem } from "./ui/layout";
import { glide } from "./ui/motion";
import { Item, Row } from "./ui/surface";

const FILTERS = [
  {
    get name() {
      return t("importRow.fileType");
    },
    extensions: ["yaml", "yml", "conf", "sgmodule", "txt"],
  },
];

const isTyping = signal(false);
const address = signal("");

export function ImportRow() {
  const choose = async () => {
    const path = await FileDialog.openFile({ filters: FILTERS });
    if (!path) return;
    glide();
    isTyping.set(false);
    await look(path);
  };
  return (
    <Item>
      <Row title={t("importRow.title")} detail={t("importRow.detail")}>
        <Button
          testID="import-file"
          label={t("importRow.chooseFile")}
          disabled={importing() !== null}
          onPress={choose}
        />
        <Button
          testID="import-address"
          label={t("importRow.fromAddress")}
          expanded={isTyping()}
          disabled={importing() !== null}
          onPress={() => {
            glide();
            isTyping.set(!isTyping());
          }}
        />
      </Row>
      <If when={isTyping()}>
        <AddressField />
      </If>
      <If when={importOwner() === null}>
        <Problem text={importProblem()} />
      </If>
    </Item>
  );
}

function AddressField() {
  onEscape(() => isTyping.set(false));
  const go = () => {
    if (address().trim()) void look(address());
  };
  return (
    <View class="flex-row items-center gap-2">
      <TextField
        testID="import-url"
        class="flex-1"
        accessibilityLabel={t("importRow.address")}
        placeholder={t("importRow.addressPlaceholder")}
        autoFocus
        value={address()}
        onChange={({ value }) => address.set(value)}
        onSubmit={go}
      />
      <Button testID="import-look" label={t("importRow.look")} busy={importing() === "look"} onPress={go} />
    </View>
  );
}
