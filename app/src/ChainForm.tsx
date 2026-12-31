// A node made of two: the traffic goes in by the one, and comes out of the other.
import { signal, View } from "nsh";
import { Subscriptions } from "app-native";
import { remember } from "./drafts";
import { t } from "./i18n";
import { act, busy, subscriptions } from "./subscriptions";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { Icon } from "./ui/icon";
import { Label } from "./ui/label";
import { Combobox } from "./ui/select";

const name = signal("");
const entry = signal("");
const landing = signal("");

/** All that can be an end of one. */
const nodes = () =>
  subscriptions()
    .filter((s) => s.enabled)
    .flatMap((s) =>
      s.nodes
        .filter((n) => n.key != null && !n.issue && !n.hidden && !n.chain.length)
        .map((n) => ({ value: `${s.name} / ${n.key}`, title: `${s.name} / ${n.name}` })),
    );

export function ChainForm(props: { onDone: () => void }) {
  const isReady = () => entry() !== "" && landing() !== "" && entry() !== landing();
  const add = async () => {
    const isSame = remember(() => [name(), entry(), landing()]);
    if (!isReady() || !(await act("add", () => Subscriptions.addChain(name(), entry(), landing())))) return;
    if (!isSame()) return;
    [name, entry, landing].forEach((field) => field.set(""));
    props.onDone();
  };
  const end = (id: string, label: string, value: () => string, onChange: (value: string) => void) => (
    <Combobox
      class="flex-1"
      testID={`chain-${id}`}
      inputTestID={`chain-${id}-input`}
      accessibilityLabel={label}
      placeholder={label}
      empty={t("chainForm.none")}
      items={nodes()}
      value={value()}
      onChange={(e) => onChange(e.value)}
    />
  );
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        {end("entry", t("chainForm.entry"), entry, (value) => entry.set(value))}
        <Icon name="chevronRight" size="sm" />
        {end("landing", t("chainForm.landing"), landing, (value) => landing.set(value))}
        <TextField
          testID="chain-name"
          class="w-40"
          accessibilityLabel={t("chainForm.name")}
          placeholder={t("chainForm.name")}
          value={name()}
          onChange={(e) => name.set(e.value)}
          onSubmit={add}
        />
        <Button
          testID="add-chain"
          variant="primary"
          label={t("common.add")}
          disabled={!isReady()}
          busy={busy().includes("add")}
          onPress={add}
        />
      </View>
      <Label kind="note">{t("chainForm.detail")}</Label>
    </View>
  );
}
