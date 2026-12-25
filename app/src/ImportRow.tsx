// The setting that brings in the config of another program.
import { signal, View } from "nsh";
import { FileDialog } from "nsh/desktop";
import type { ImportReport, LeftOut } from "app-native";
import {
  addImport,
  closeImport,
  importing,
  importOwner,
  importProblem,
  isImported,
  look,
  report,
  setTakesRest,
  summaryOf,
  takesRest,
} from "./imports";
import { status, toggle } from "./kernel";
import { openPage } from "./navigation";
import { targetName } from "./rules";
import { Button } from "./ui/button";
import { Switch } from "./ui/choice";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { glide } from "./ui/motion";
import { Item, Row } from "./ui/surface";

const FILTERS = [{ name: "配置文件", extensions: ["yaml", "yml", "conf", "sgmodule", "txt"] }];
/** What was left out is mostly of a few kinds, so some of it tells enough. */
const FEW = 5;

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
      <Row
        title="从其他软件导入"
        detail="Clash、mihomo 或 Surge 的配置，以及 Surge 模块里的规则。只添加，不改动你自己的规则和策略组。"
      >
        <Button testID="import-file" label="选择文件…" disabled={importing() !== null} onPress={choose} />
        <Button
          testID="import-address"
          label="从网址…"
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
        <ImportSteps />
      </If>
    </Item>
  );
}

/** What the import would do or did, and what went wrong, where it was asked for. */
export function ImportSteps() {
  return (
    <>
      <Problem text={importProblem()} />
      <If when={report()}>{(r) => <Report of={r()} />}</If>
    </>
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
        accessibilityLabel="配置的网址"
        placeholder="https:// 开头的网址"
        autoFocus
        value={address()}
        onChange={({ value }) => address.set(value)}
        onSubmit={go}
      />
      <Button testID="import-look" label="查看内容" busy={importing() === "look"} onPress={go} />
    </View>
  );
}

/** What it adds and what it leaves out, before and after. */
function Report(props: { of: ImportReport }) {
  const showAll = signal(false);
  const skipped = () => props.of.skipped;
  const shown = () => (showAll() ? skipped() : skipped().slice(0, FEW));
  const close = () => {
    glide();
    closeImport();
  };
  const detail = () => {
    if (isImported()) return "导入前的内容留了备份，可以在下面恢复。";
    const { rules, replaces, known, nodes, follows } = props.of;
    const parts = [
      nodes && follows ? "节点会跟着订阅每天更新。" : "",
      nodes && !follows ? "这些节点不会自动更新，有订阅链接的请在“订阅”页添加。" : "",
      rules ? `规则会放在“${props.of.name}”分组，排在你自己的规则后面。` : "",
      replaces ? "上次导入的同名分组会被替换。" : "",
      known ? `${known} 条规则已经有了，不再添加。` : "",
    ];
    return parts.join("");
  };
  /** The sets come through the kernel, so without it the import would end half way. */
  const needsKernel = () => !isImported() && props.of.sets > 0 && status().kind !== "running";
  return (
    <View class="gap-3">
      <View class="gap-1">
        <Label>{`${isImported() ? "已从" : "将从"}「${props.of.name}」添加 ${summaryOf(props.of)}`}</Label>
        <If when={detail()}>{(text) => <Label kind="note">{text()}</Label>}</If>
      </View>
      <If when={isImported() ? null : props.of.rest}>
        {(rest) => (
          <Row
            title={`其他流量改走「${targetName(rest())}」`}
            detail="没有命中任何规则的流量，和原来的配置走同一条线路。"
          >
            <Switch
              testID="import-rest"
              accessibilityLabel="其他流量也按这份配置"
              checked={takesRest()}
              disabled={importing() !== null}
              onChange={({ checked }) => setTakesRest(checked)}
            />
          </Row>
        )}
      </If>
      <If when={needsKernel()}>
        <Row title="需要先打开代理" detail="规则集要通过代理下载。">
          <Button testID="import-start" label="打开代理" busy={status().kind === "starting"} onPress={toggle} />
        </Row>
      </If>
      <If when={skipped().length}>
        <View class="gap-1">
          <Label kind="detail">{`${skipped().length} 项没有照搬`}</Label>
          <Each of={shown()} key="index">
            {(item: () => LeftOut) => (
              <Label kind="note" class="select-text">
                {`${item().what}：${item().why}`}
              </Label>
            )}
          </Each>
          <If when={skipped().length > shown().length}>
            <View class="flex-row pt-1">
              <Button
                testID="import-all-skipped"
                size="sm"
                label={`显示全部 ${skipped().length} 项`}
                onPress={() => {
                  glide();
                  showAll.set(true);
                }}
              />
            </View>
          </If>
        </View>
      </If>
      <View class="flex-row items-center justify-end gap-2">
        <If
          when={isImported()}
          else={
            <>
              <Button testID="cancel-import" label="取消" disabled={importing() !== null} onPress={close} />
              <Button
                testID="add-import"
                variant="primary"
                label="导入"
                busy={importing() === "add"}
                disabled={needsKernel()}
                onPress={addImport}
              />
            </>
          }
        >
          <Button testID="close-import" label="关闭" onPress={close} />
          <If when={props.of.rules}>
            <Button testID="see-import" label="查看规则" onPress={() => openPage("rules")} />
          </If>
        </If>
      </View>
    </View>
  );
}
