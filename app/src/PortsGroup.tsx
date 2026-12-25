// The settings of the ports with a way of their own.
import { cleanup, Clipboard, signal, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { Ports, type Port, type PortRule } from "app-native";
import { message } from "./kernel";
import { terminalCommand } from "./menus";
import {
  addPortRule,
  changePort,
  changePortRule,
  closePort,
  editPort,
  leavePort,
  loadPorts,
  newPort,
  NO_DRAFT,
  portDraft,
  ports,
  portTargets,
  removePort,
  removePortRule,
  savePort,
} from "./ports";
import { ProblemOf, Settings } from "./SettingRow";
import { ConditionFields, isAboutProgram } from "./RulePanels";
import { RightsNotice } from "./RulesTabs";
import { targetName } from "./rules";
import { changing, reportProblem } from "./settings";
import { Button, Disclosure, IconButton } from "./ui/button";
import { confirm } from "./ui/dialog";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Combobox } from "./ui/select";
import { Item, Row } from "./ui/surface";

const REFRESH_MS = 5000;

export function PortsGroup() {
  void loadPorts().catch((e) => reportProblem("ports", message(e)));
  // One that another program had is open again without anybody's doing.
  const timer = setInterval(() => {
    if (ports().some((p) => p.taken)) void loadPorts().catch(() => {});
  }, REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const isAdding = () => portDraft()?.old === null;
  const isShown = signal(false);
  const showExtension = async () => {
    try {
      await Ports.showExtension();
      glide();
      isShown.set(true);
    } catch (e) {
      reportProblem("ports", message(e));
    }
  };
  return (
    <Settings title="只给一部分软件">
      <Item>
        <Row title="固定线路的端口" detail="连接这个端口的软件走指定的线路，不受规则页和模式影响。">
          <If when={ports().length}>
            <Button testID="show-extension" label="浏览器扩展…" onPress={() => void showExtension()} />
          </If>
          <Button
            testID="add-port"
            label="添加端口…"
            expanded={isAdding()}
            disabled={changing()}
            onPress={() => void (isAdding() ? leavePort() : newPort())}
          />
        </Row>
        <If when={isShown()}>
          <Label kind="note">
            已在访达中显示 extension
            文件夹。打开浏览器的扩展管理页，开启“开发者模式”，选择“加载已解压的扩展程序”，再选这个文件夹。每个浏览器
            Profile 各自安装，各填一个端口。
          </Label>
        </If>
        <If when={isAdding()}>
          <PortFields />
        </If>
        <If when={!portDraft()}>
          <ProblemOf subject="ports" />
        </If>
      </Item>
      <Each of={ports()} key={(p: Port) => p.port}>
        {(port) => <PortRow of={port()} />}
      </Each>
    </Settings>
  );
}

async function remove(port: Port) {
  const goOn = await confirm({
    title: `删除端口 ${port.port}？`,
    description: "使用这个端口的软件将无法联网，要改用其他端口。",
    action: "删除",
  });
  if (goOn) await removePort(port.port);
}

function PortRow(props: { of: Port }) {
  const detail = () => {
    const { target, rules } = props.of;
    const isGone = target !== "" && portTargets().length > 0 && !portTargets().includes(target);
    const own = rules.length ? `先按自己的 ${rules.length} 条规则` : "";
    const rest = own && target ? "其余" : "";
    const way = isGone
      ? `「${target}」已不存在，连接会被拒绝`
      : target
        ? `${rest}走 ${targetName(target)}`
        : "其余按规则页";
    const limits = () => {
      const { down, up } = props.of;
      const each = [down ? `下载 ${down}` : "", up ? `上传 ${up}` : ""].filter((l) => l !== "");
      return each.length ? `限速${each.join("、")} Mbps` : "";
    };
    return [props.of.note, own, way, props.of.user ? "需要密码" : "", limits()].filter((p) => p !== "").join("，");
  };
  const actions = (): MenuItem[] => [
    { label: "复制地址", onSelect: () => void Clipboard.writeText(`127.0.0.1:${props.of.port}`) },
    {
      label: "复制终端代理命令",
      onSelect: () => void Clipboard.writeText(terminalCommand(props.of.port, props.of.user)),
    },
    { type: "separator" },
    {
      label: "修改…",
      onSelect: () => void editPort(props.of),
    },
    { label: "删除…", destructive: true, onSelect: () => void remove(props.of) },
  ];
  return (
    <Item>
      <Row title={`127.0.0.1:${props.of.port}`} detail={detail()}>
        <Dropdown
          testID={`port-more-${props.of.port}`}
          accessibilityLabel={`端口 ${props.of.port} 的更多操作`}
          disabled={changing()}
          items={actions()}
        />
      </Row>
      <Problem
        text={props.of.taken ? "端口被其他软件占用，现在连不上。退出那个软件后会自动打开，也可以换一个端口。" : ""}
      />
      <If when={portDraft()?.old === props.of.port}>
        <PortFields />
      </If>
    </Item>
  );
}

function PortFields() {
  onEscape(() => void leavePort());
  const now = () => portDraft() ?? NO_DRAFT;
  /** Open from the start for a port that has any of it. */
  const showsMore = signal(!!(now().user || now().down || now().up));
  const moreSummary = () =>
    [now().user ? "需要密码" : "", now().down || now().up ? "有限速" : ""].filter((p) => p !== "").join("，") ||
    "没有设置";
  const ways = () => [
    // Without rules of its own it would be the port that is there already.
    ...(now().rules.length ? [{ value: "", title: "按规则页" }] : []),
    ...portTargets().map((t) => ({ value: t, title: targetName(t) })),
  ];
  return (
    <View class="gap-4 pt-1">
      <View class="flex-row gap-3">
        <Field title="端口">
          <TextField
            testID="port-number"
            class="w-24"
            accessibilityLabel="端口"
            autoFocus
            value={now().port}
            onChange={({ value }) => changePort({ port: value.replace(/\D/g, "") })}
            onSubmit={savePort}
          />
        </Field>
        <Field title={now().rules.length ? "其余流量的线路" : "线路"}>
          <Combobox
            testID="port-target"
            inputTestID="port-target-search"
            accessibilityLabel="线路"
            placeholder="策略组或节点"
            items={ways()}
            value={now().target}
            onChange={({ value }) => changePort({ target: value })}
            empty="没有符合的策略组或节点"
          />
        </Field>
        <View class="flex-1">
          <Field title="备注">
            <TextField
              testID="port-note"
              accessibilityLabel="备注"
              placeholder="可以留空"
              value={now().note}
              onChange={({ value }) => changePort({ note: value })}
              onSubmit={savePort}
            />
          </Field>
        </View>
      </View>
      <Field title="自己的规则" detail="从上往下匹配，都没有命中的走上面选的线路。只影响这个端口。">
        <View class="gap-2 pt-1">
          <Each of={now().rules} key="index">
            {(rule, at) => <OwnRule of={rule()} at={at()} />}
          </Each>
          <View class="flex-row">
            <Button
              testID="add-port-rule"
              label="添加规则"
              onPress={() => {
                glide();
                addPortRule();
              }}
            />
          </View>
        </View>
      </Field>
      <If when={now().rules.some(isAboutProgram)}>
        <RightsNotice />
      </If>
      <View class="flex-row">
        <Disclosure
          testID="port-more-options"
          expanded={showsMore()}
          onPress={() => {
            glide();
            showsMore.set(!showsMore());
          }}
        >
          <Label>密码和限速</Label>
          <Label kind="note" class="flex-1">
            {moreSummary()}
          </Label>
        </Disclosure>
      </View>
      <If when={showsMore()}>
        <MoreFields />
      </If>
      <View class="flex-row items-center justify-end gap-2">
        <View class="flex-1">
          <ProblemOf subject="ports" />
        </View>
        <Button testID="cancel-port" label="取消" disabled={changing()} onPress={closePort} />
        <Button testID="save-port-way" variant="primary" label="保存" busy={changing()} onPress={savePort} />
      </View>
    </View>
  );
}

/** What few ports have: a password, and limits. */
function MoreFields() {
  const now = () => portDraft() ?? NO_DRAFT;
  const hasPassword = () => ports().some((p) => p.port === now().old && p.user !== "");
  return (
    <>
      <Field title="密码" detail="不填用户名就不需要密码。云帆的浏览器扩展不支持有密码的端口。">
        <View class="flex-row gap-3 pt-1">
          <TextField
            testID="port-user"
            class="flex-1"
            accessibilityLabel="用户名"
            placeholder="用户名"
            value={now().user}
            onChange={({ value }) => changePort({ user: value })}
            onSubmit={savePort}
          />
          <TextField
            testID="port-password"
            class="flex-1"
            masked
            accessibilityLabel="密码"
            placeholder={hasPassword() ? "密码，留空不修改" : "密码"}
            value={now().password}
            onChange={({ value }) => changePort({ password: value })}
            onSubmit={savePort}
          />
        </View>
      </Field>
      <View class="gap-1">
        <View class="flex-row gap-3">
          <LimitField
            testID="port-down"
            title="下载限速（Mbps）"
            value={now().down}
            onChange={(down) => changePort({ down })}
          />
          <LimitField
            testID="port-up"
            title="上传限速（Mbps）"
            value={now().up}
            onChange={(up) => changePort({ up })}
          />
        </View>
        <Label kind="note">
          这个端口的所有连接共用，只限
          TCP。限速由云帆转发来实现，所以连接页显示的软件是云帆，按软件的规则对这个端口不起作用。
        </Label>
      </View>
    </>
  );
}

function LimitField(props: { testID: string; title: string; value: string; onChange: (value: string) => void }) {
  return (
    <View class="flex-1">
      <Field title={props.title}>
        <TextField
          testID={props.testID}
          accessibilityLabel={props.title}
          placeholder="不限"
          value={props.value}
          onChange={({ value }) => props.onChange(value.replace(/[^\d.]/g, ""))}
          onSubmit={savePort}
        />
      </Field>
    </View>
  );
}

function OwnRule(props: { of: PortRule; at: number }) {
  const targets = () => ["REJECT", ...portTargets()].map((t) => ({ value: t, title: targetName(t) }));
  return (
    <View class="flex-row items-center gap-2">
      <ConditionFields
        of={props.of}
        quiet={props.of.value !== ""}
        onChange={(condition) => changePortRule(props.at, condition)}
        onSubmit={() => void savePort()}
      />
      <Combobox
        class="w-40"
        testID={`port-rule-target-${props.at}`}
        accessibilityLabel="去向"
        items={targets()}
        value={props.of.target}
        onChange={({ value }) => changePortRule(props.at, { target: value })}
        empty="没有符合的策略组或节点"
      />
      <IconButton
        testID={`remove-port-rule-${props.at}`}
        icon="x"
        label="删除这条规则"
        onPress={() => {
          glide();
          removePortRule(props.at);
        }}
      />
    </View>
  );
}
