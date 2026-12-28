// Every control in every look and state, to judge a change of `ui` before the pages use it. It is no
// part of the app: `nsh dev src/Gallery.tsx` shows it.
import { mount, setColorScheme, signal, View, type JSX } from "nsh";
import {
  Button,
  CardsTitle,
  ChosenMark,
  Disclosure,
  Entries,
  Entry,
  IconButton,
  Option,
  Options,
  Tile,
} from "./ui/button";
import { Bar, ChartKeys, DayChart, Marks, Spark, Split, WayIcon } from "./ui/chart";
import { Choices, NavTabs, Switch, Tabs } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { Dialog } from "./ui/dialog";
import { Field, TextField } from "./ui/field";
import { Icon, ICONS, type IconName } from "./ui/icon";
import { Journey } from "./ui/journey";
import { Figure, Label } from "./ui/label";
import { Empty, Page, Problem } from "./ui/layout";
import { ListRow, ListTitle } from "./ui/list";
import { Dropdown, MenuTile } from "./ui/menu";
import { Check, Notice, Toast } from "./ui/notice";
import { Steps } from "./ui/steps";
import { Route } from "./ui/route";
import { Scene, Voyage } from "./ui/scene";
import { Combobox, Select } from "./ui/select";
import { Card, Group, Item, Meter, OpenForm, Panel, Row } from "./ui/surface";
import { WayMark } from "./ui/way";

const VARIANTS = ["primary", "secondary", "danger", "ghost"] as const;
const KINDS = ["display", "page", "title", "heading", "body", "detail", "note"] as const;
const THREE = ["第一项", "第二项", "第三项"].map((label, value) => ({ value, label }));
/** A minute of speeds that come and go. */
const WAVES = Array.from({ length: 60 }, (_, i) => 200_000 * (1 + Math.sin(i / 3)) * (1 + Math.cos(i / 7)));
const LOOKS = [
  { value: "light" as const, label: "浅色" },
  { value: "dark" as const, label: "深色" },
];
const MENU = [
  { label: "修改…", onSelect: () => {} },
  { label: "勾选的项", checked: true, onSelect: () => {} },
  { label: "不可用", disabled: true },
  { label: "移到", submenu: [{ label: "下一级", onSelect: () => {} }] },
  { type: "separator" as const },
  { label: "删除…", destructive: true, onSelect: () => {} },
];

function Section(props: { title: string; children?: JSX.Element }) {
  return (
    <View class="gap-2">
      <Label kind="heading">{props.title}</Label>
      <View class="flex-row flex-wrap items-center gap-2">{props.children}</View>
    </View>
  );
}

function Gallery() {
  const look = signal<"light" | "dark">("light");
  const at = signal(0);
  const on = signal(true);
  const text = signal("文字");
  const shown = signal(false);
  const choose = ({ value }: { value: number }) => at.set(value);
  return (
    <View class="flex-1 bg-background pt-4">
      <Page>
        <Tabs
          accessibilityLabel="外观"
          of={LOOKS}
          value={look()}
          onChange={({ value }) => {
            look.set(value);
            setColorScheme(value);
          }}
        />
        <Each of={["md", "sm"] as const}>
          {(size) => (
            <Section title={`Button ${size()}`}>
              <Each of={VARIANTS}>
                {(variant) => (
                  <>
                    <Button variant={variant()} size={size()} label="保存" onPress={() => {}} />
                    <Button variant={variant()} size={size()} label="不可用" disabled onPress={() => {}} />
                    <Button variant={variant()} size={size()} label="进行中" busy onPress={() => {}} />
                  </>
                )}
              </Each>
            </Section>
          )}
        </Each>
        <Section title="Select、Dropdown、Combobox、TextField">
          <Select accessibilityLabel="选择" of={THREE} value={at()} onChange={choose} />
          <Select accessibilityLabel="安静的选择" quiet of={THREE} value={at()} onChange={choose} />
          <Select accessibilityLabel="停用的选择" quiet muted of={THREE} value={at()} onChange={choose} />
          <Dropdown label="菜单" items={MENU} />
          <Dropdown accessibilityLabel="更多操作" items={MENU} />
          <IconButton icon="activity" label="图标按钮" onPress={() => {}} />
          <IconButton quiet icon="restart" label="安静的图标按钮" onPress={() => {}} />
          <IconButton quiet busy icon="restart" label="进行中的图标按钮" onPress={() => {}} />
          <IconButton quiet small icon="route" label="小的图标按钮" onPress={() => {}} />
          <IconButton disabled icon="activity" label="不可用的图标按钮" onPress={() => {}} />
          <Dropdown accessibilityLabel="不可用" disabled items={MENU} />
          <Combobox
            accessibilityLabel="查找"
            items={THREE.map((t) => ({ value: t.label, title: t.label }))}
            value={THREE[at()]!.label}
            empty="没有找到"
            onChange={() => {}}
          />
          <TextField accessibilityLabel="输入" value={text()} onChange={({ value }) => text.set(value)} />
          <TextField accessibilityLabel="空的输入" placeholder="占位文字" value="" />
        </Section>
        <Section title="Tabs、Choices、Switch">
          <Tabs accessibilityLabel="视图" of={THREE} value={at()} onChange={choose} />
          <Tabs
            accessibilityLabel="有提醒的视图"
            of={THREE.map((t) => ({ ...t, attention: t.value === 2 ? "需要处理的事" : "" }))}
            value={at()}
            onChange={choose}
          />
          <Choices accessibilityLabel="设置" of={THREE} value={at()} onChange={choose} />
          <Switch accessibilityLabel="开关" checked={on()} onChange={({ checked }) => on.set(checked)} />
          <Switch accessibilityLabel="不可用" disabled checked={on()} onChange={() => {}} />
        </Section>
        <View class="gap-2">
          <Label kind="heading">Options</Label>
          <Options accessibilityLabel="选项">
            <Each of={THREE}>
              {(item) => (
                <Option selected={item().value === at()} onPress={() => at.set(item().value)}>
                  <Label>{item().label}</Label>
                </Option>
              )}
            </Each>
          </Options>
          <Options cards accessibilityLabel="卡片">
            <Each of={THREE}>
              {(item) => (
                <Option card selected={item().value === at()} onPress={() => at.set(item().value)}>
                  <View class="flex-row items-center gap-2">
                    <Clipped class="flex-1" text={item().label} />
                    <ChosenMark />
                  </View>
                  <Label kind="note">说明</Label>
                </Option>
              )}
            </Each>
            <CardsTitle>
              <Label kind="note" tone="strong">
                下面几项的共同点
              </Label>
            </CardsTitle>
            <Option card selected={false} onPress={() => {}}>
              <Label>第四项</Label>
            </Option>
          </Options>
        </View>
        <Section title="Label">
          <Each of={KINDS}>{(kind) => <Label kind={kind()}>{kind()}</Label>}</Each>
          <Label kind="figure">12.3 GB</Label>
          <Label tone="success">success</Label>
          <Label tone="warning">warning</Label>
          <Label tone="danger">danger</Label>
        </Section>
        <Section title="Icon">
          <Each of={Object.keys(ICONS) as IconName[]}>{(name) => <Icon name={name()} />}</Each>
        </Section>
        <Notice text="发生了什么。" detail="更多说明。">
          <Button label="关闭" onPress={() => {}} />
        </Notice>
        <Notice tone="danger" text="出了什么问题。" detail="原因。">
          <Button label="重试" onPress={() => {}} />
        </Notice>
        <Group>
          <Item>
            <Row title="设置" detail="说明这个设置。">
              <Button label="修改…" onPress={() => {}} />
            </Row>
          </Item>
          <Item>
            <Row title="出错的设置" detail="说明这个设置。">
              <Switch accessibilityLabel="出错的设置" checked={false} onChange={() => {}} />
            </Row>
            <Problem text="为什么没有改成" />
          </Item>
        </Group>
        <Card class="p-3">
          <Label>卡片</Label>
        </Card>
        <Card class="gap-4 p-3">
          <Field title="编辑中的卡片" detail="填写说明。">
            <TextField multiline accessibilityLabel="多行" value={text()} onChange={(e) => text.set(e.value)} />
          </Field>
        </Card>
        <View>
          <ListTitle>
            <Disclosure expanded={on()} onPress={() => on.set(!on())}>
              <Label kind="heading">分组</Label>
            </Disclosure>
          </ListTitle>
          <ListRow nested menu={MENU}>
            <Label class="flex-1">有右键菜单的行</Label>
            <Dropdown accessibilityLabel="更多操作" items={MENU} />
          </ListRow>
          <ListRow divided>
            <Label class="w-40">图表的条</Label>
            <Bar share={0.6} down={3} up={1} />
          </ListRow>
        </View>
        <OpenForm>
          <Label>从工具栏打开的表单</Label>
        </OpenForm>
        <Meter accessibilityLabel="用量" share={0.4} short={false} />
        <Meter accessibilityLabel="快用完" share={0.95} short />
        <Marks
          hint="最近的测速"
          of={[
            { size: 0.1, tone: "success" },
            { size: 0.6, tone: "muted" },
            { size: 1, tone: "danger" },
          ]}
        />
        <ChartKeys />
        <WayIcon of="down" />
        <WayIcon of="up" />
        <DayChart
          accessibilityLabel="按日期"
          mostText="9 GB"
          of={[4, 0, 9].map((amount, i) => ({ name: `12-0${i + 1}`, down: amount, up: 1, hint: `${amount} GB` }))}
        />
        <DayChart
          accessibilityLabel="按日期，写出数量"
          of={[4, 0, 9].map((amount, i) => ({
            name: `0${i + 1}`,
            down: amount,
            up: 1,
            hint: `${amount} GB`,
            text: `${amount} GB`,
          }))}
        />
        <Panel icon="chartColumn" title="一张卡片" about="说明" class="w-60">
          <Figure text="6.7 GB" />
        </Panel>
        <Spark way="down" of={WAVES} length={60} every={1000} />
        <Spark way="up" of={WAVES} length={60} every={1000} />
        <Steps at={1} of={THREE.map(({ label }) => ({ name: label, accessibilityLabel: label }))} />
        <Section title="WayMark">
          <Each of={["node", "direct", "blocked"] as const}>{(way) => <WayMark of={way()} />}</Each>
        </Section>
        <Entries accessibilityLabel="列表">
          <Each of={THREE}>
            {(item) => (
              <Entry selected={item().value === at()} onPress={() => at.set(item().value)}>
                <Label>{item().label}</Label>
              </Entry>
            )}
          </Each>
        </Entries>
        <View class="flex-row gap-6">
          <Each of={[false, true]}>
            {(compact) => (
              <View class={compact() ? "w-18" : "w-50"}>
                <NavTabs
                  compact={compact()}
                  accessibilityLabel="页面"
                  of={THREE.map((t) => ({ ...t, icon: "anchor" as const, attention: t.value ? "" : "需要处理" }))}
                  value={at()}
                  onChange={choose}
                />
              </View>
            )}
          </Each>
        </View>
        <Empty text="没有内容时。">
          <Button variant="primary" label="添加…" onPress={() => {}} />
        </Empty>
        <Switch accessibilityLabel="扬帆" checked={on()} onChange={({ checked }) => on.set(checked)} />
        <Scene size="large" sailing={on()} />
        <Card>
          <Voyage title="流量经过 东京 02" detail="说明。" sailing={on()}>
            <Button variant="light" label="启动" onPress={() => {}} />
          </Voyage>
          <View class="px-4 pb-4">
            <Route
              tone={on() ? "node" : "off"}
              of={[
                { icon: "laptop", kind: "来源", name: "这台 Mac", detail: "TUN 模式" },
                { icon: "anchor", kind: "节点", name: "东京 02", detail: "71 ms", onPress: () => {} },
                { icon: "globe", kind: "出口", name: "日本 东京" },
              ]}
            />
          </View>
        </Card>
        <Card class="w-50">
          <MenuTile accessibilityLabel="有菜单的一块" items={MENU}>
            <Label>有菜单的一块</Label>
          </MenuTile>
          <Tile accessibilityLabel="能点的一块" onPress={() => {}}>
            <Label>能点的一块</Label>
          </Tile>
        </Card>
        <Check isFine text="系统正在转发其他设备的流量" />
        <Check isFine={false} text="这台电脑在用 Wi-Fi" />
        <Journey
          of={[
            { icon: "activity", kind: "软件", name: "curl", facts: ["/usr/bin/curl"] },
            { icon: "arrowLeftRight", kind: "目标", name: "a.example:443", facts: ["超时"], isBroken: true },
          ]}
        />
        <Section title="Dialog">
          <Button label="打开对话框…" onPress={() => shown.set(true)} />
        </Section>
      </Page>
      <Toast text="已完成" onClose={() => {}}>
        <Button variant="ghost" label="关闭" onPress={() => {}} />
      </Toast>
      <Dialog open={shown()} accessibilityLabel="对话框" onClose={() => shown.set(false)}>
        <Label kind="title">对话框</Label>
        <View class="flex-row justify-end">
          <Button label="关闭" onPress={() => shown.set(false)} />
        </View>
      </Dialog>
    </View>
  );
}

mount(() => <Gallery />);
