// Which of the usual sites open, which way each goes, and what is wrong with those that do not.
import { cleanup, signal, View } from "nsh";
import { closeCheck } from "./network";
import { linesOf } from "./groups";
import { counted, t, type TranslationKey } from "./i18n";
import { showLog } from "./Logs";
import { addSite, culprit, didOpen, loadSites, own, removeSite, results, sites, visitAll, visiting } from "./sites";
import { Button, IconButton } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { TextField } from "./ui/field";
import { Baseline, Label } from "./ui/label";
import { Problem, Tall } from "./ui/layout";

export function SiteCheck() {
  const typed = signal("");
  const isWrong = signal(false);
  void loadSites().then(() => visitAll());
  cleanup(() => isWrong.set(false));
  const add = () => {
    isWrong.set(!addSite(typed()));
    if (!isWrong()) typed.set("");
  };
  const all = () => sites().flatMap((s) => s.hosts);
  const bad = () => all().filter((h) => results().has(h) && !visiting().includes(h) && !didOpen(results().get(h)));
  const summary = () => {
    if (visiting().length) return t("sites.visiting", { left: visiting().length });
    if (!bad().length) return t("sites.allOpen", { sites: counted("site", all().length) });
    const by = culprit();
    const some = t("sites.someFail", { sites: counted("site", bad().length) });
    return by ? t("sites.byOne", { some, node: linesOf(by).title }) : some;
  };
  return (
    <View class="min-h-0 shrink gap-3">
      <Label tone={!visiting().length && bad().length ? "danger" : undefined} live>
        {summary()}
      </Label>
      <Tall>
        <Each of={sites()} key={(s: ReturnType<typeof sites>[number]) => s.kind}>
          {(group) => (
            <View class="gap-1">
              <Label kind="note">{t(`sites.${group().kind}` as TranslationKey)}</Label>
              <Each of={group().hosts} key={(h: string) => h}>
                {(host) => <Site host={host()} />}
              </Each>
            </View>
          )}
        </Each>
        <Label kind="note">{t("sites.detail")}</Label>
      </Tall>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="site-address"
          class="flex-1"
          accessibilityLabel={t("sites.add")}
          placeholder={t("sites.addPlaceholder")}
          value={typed()}
          onChange={({ value }) => typed.set(value)}
          onSubmit={add}
        />
        <Button testID="add-site" label={t("common.add")} onPress={add} />
      </View>
      <Problem text={isWrong() ? t("sites.wrong") : ""} />
    </View>
  );
}

function Site(props: { host: string }) {
  const result = () => results().get(props.host);
  const visit = () => {
    const now = result();
    return now && !("failed" in now) ? now : null;
  };
  const isBusy = () => visiting().includes(props.host);
  const answer = () => {
    if (isBusy()) return t("sites.busy");
    if (!result()) return "";
    const delay = visit()?.delay;
    return delay != null ? `${delay} ms` : t(`sites.${visit()?.problem || "other"}` as TranslationKey);
  };
  const isBad = () => !isBusy() && !!result() && !didOpen(result());
  /** The rule, and where it leads. */
  const way = () => {
    const end = visit()?.way.at(-1);
    return end ? `${visit()!.condition} → ${linesOf(end).title}` : "";
  };
  const reason = () => {
    const now = result();
    return now && "failed" in now ? now.failed : (now?.reason ?? "");
  };
  const seeLog = () => {
    closeCheck();
    showLog(props.host);
  };
  return (
    <View class="gap-0.5">
      <View class="min-h-6 flex-row items-center gap-3" testID={`site-${props.host}`}>
        <Baseline>
          <Label class="w-44 truncate">{props.host}</Label>
          <Clipped kind="note" class="flex-1" text={way()} />
          <Label tone={isBad() ? "danger" : didOpen(result()) && !isBusy() ? "success" : "muted"} class="tabular-nums">
            {answer()}
          </Label>
        </Baseline>
        <If when={isBad()}>
          <IconButton quiet small icon="scrollText" label={t("connections.log")} onPress={seeLog} />
        </If>
        <If when={own().includes(props.host)}>
          <IconButton
            quiet
            small
            icon="x"
            label={t("sites.remove", { host: props.host })}
            onPress={() => removeSite(props.host)}
          />
        </If>
      </View>
      <If when={isBad() && reason()}>
        <Label kind="note" class="select-text">
          {reason()}
        </Label>
      </If>
    </View>
  );
}
