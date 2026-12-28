// One connection: the way it takes, stop by stop, and what can be done about it.
import { computed, resource, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { Kernel, type Connection } from "app-native";
import { deviceAt } from "./devices";
import { isAddress, siteOf } from "./domains";
import { exitPlace, exitIp } from "./exits";
import { bytes, dateTime, delayText, duration, rate } from "./format";
import { linesOf } from "./groups";
import { clauses, t, type TranslationKey } from "./i18n";
import { disconnect, groups, snapshot } from "./kernel";
import { showLog } from "./Logs";
import { showRule } from "./RulePanels";
import { addRule, targetName, targets } from "./rules";
import { Button } from "./ui/button";
import { Journey, type Stop } from "./ui/journey";
import { Label } from "./ui/label";
import { Dropdown } from "./ui/menu";

export const node = (c: Connection) => targetName(c.chain[0] ?? "");
/** The program, or for what comes from elsewhere the device. */
export const maker = (c: Connection) => c.process || deviceAt(c.source);
/** The port at the program's end, by which other tools name the connection. */
export const port = (c: Connection) => c.source.slice(c.source.lastIndexOf(":") + 1);
export const opened = (c: Connection) => Date.parse(c.start);
export const age = (c: Connection) => (c.end ?? Date.now()) - opened(c);

export const hostOf = (c: Connection) => c.host.slice(0, c.host.lastIndexOf(":"));
/** The group its rule leads to, and the node: `AI · 东京 01`. The subscription would take the room, and is among
 * the details. */
export function wayOf(c: Connection): string {
  const group = c.chain.length > 1 ? targetName(c.chain.at(-1)!) : "";
  return [group, linesOf(node(c)).title].filter((part) => part !== "").join(" · ");
}

export function ConnectionDetails(props: { of: Connection; onClose: () => void }) {
  // It goes on while it is looked at, and stays as it was last when it ends.
  const live = () => (props.of.end == null ? snapshot().connections.find((now) => now.id === props.of.id) : undefined);
  const isOpen = () => !!live();
  /** As it was last. The list no longer has one that ended since. */
  const c = computed((before: Connection | undefined) => {
    const now = live();
    if (now) return now;
    const last = before?.id === props.of.id ? before : props.of;
    return last.end == null ? { ...last, end: Date.now() } : last;
  });
  // Nothing went wrong with one that is open.
  const failure = resource(
    () => !isOpen(),
    () => Kernel.failureOf(props.of.source).catch(() => null),
  );
  const delay = () => {
    const tag = props.of.chain[0];
    const member = groups()
      .flatMap((g) => g.members)
      .find((m) => m.name === tag);
    return member?.delay != null ? delayText(member.delay) : "";
  };
  const stops = (): Stop[] => {
    const now = c();
    const [end = "", ...led] = now.chain;
    // The kernel lists the node first; people read the way the traffic goes.
    const through = led.reverse().map(targetName).join(" → ");
    const why = failure();
    const isOther = !now.process && !!deviceAt(now.source);
    const isBlocked = end === "REJECT";
    return [
      {
        icon: "activity",
        kind: isOther ? t("connections.device") : t("connections.app"),
        name: maker(now) || t("connections.unknown"),
        facts: [now.processPath, now.source],
      },
      {
        icon: "route",
        kind: t("connections.rule"),
        name: now.rule,
        facts: [through],
        action: {
          testID: "connection-rule",
          label: t("connections.seeRule"),
          onPress: () => {
            props.onClose();
            showRule(now.rule);
          },
        },
      },
      {
        icon: "anchor",
        kind: t("connections.exit"),
        name: isBlocked ? t("connections.blocked") : targetName(end),
        facts: isBlocked ? [t("connections.blockedDetail")] : [clauses([exitPlace(end), exitIp(end), delay()])],
        isBroken: isBlocked,
      },
      {
        icon: "arrowLeftRight",
        kind: t("connections.target"),
        name: now.host,
        facts: [
          clauses([now.network.toUpperCase(), now.address]),
          why
            ? t("connections.failed", { problem: t(`sites.${why.problem}` as TranslationKey), reason: why.reason })
            : "",
        ],
        isBroken: !!why && !isBlocked,
      },
    ];
  };
  const figures = () => {
    const now = c();
    const speed = isOpen() ? t("connections.moved", { down: rate(now.download), up: rate(now.upload) }) : "";
    return [
      [
        t("connections.traffic"),
        t("connections.moved", { down: bytes(now.downloadTotal), up: bytes(now.uploadTotal) }),
      ],
      [t("connections.speed"), speed],
      [t("connections.ended"), isOpen() ? "" : dateTime(now.end ?? Date.now())],
      [t("connections.started"), t("connections.since", { time: dateTime(opened(now)), age: duration(age(now)) })],
    ].filter(([, value]) => value !== "") as [string, string][];
  };
  return (
    <>
      <Journey of={stops()} />
      <View class="gap-1 border-t border-border pt-3">
        <Each of={figures()} key="index">
          {(figure) => (
            <View class="flex-row gap-3">
              <Label kind="note" class="w-20">
                {figure()[0]}
              </Label>
              <Label kind="note" tone="strong" class="flex-1 tabular-nums select-text">
                {figure()[1]}
              </Label>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row items-center gap-2">
        <Each of={subjects(props.of)} key="index">
          {(subject) => (
            <Dropdown label={subject().label} disabled={!targets().length} items={sendTo(subject(), props.onClose)} />
          )}
        </Each>
        <If when={isOpen()}>
          <Button
            testID="end-connection"
            variant="danger"
            label={t("connections.end")}
            onPress={() => {
              void disconnect(props.of.id);
              props.onClose();
            }}
          />
        </If>
        <View class="flex-1" />
        <Button
          testID="connection-log"
          label={t("connections.log")}
          onPress={() => {
            props.onClose();
            void openLog(props.of);
          }}
        />
        <Button testID="close-details" label={t("common.close")} onPress={props.onClose} />
      </View>
    </>
  );
}

/** Shows all the kernel says about it. The address says at least why there is nothing. */
export async function openLog(c: Connection) {
  showLog((await Kernel.logNumber(c.source).catch(() => null)) ?? c.source);
}

export interface Subject {
  label: string;
  kind: string;
  value: string;
  /** The whole site, when the host is only a part of one. */
  site?: string;
}

/** The host as what a rule can send elsewhere. */
export const whereTo = (host: string): Subject =>
  isAddress(host)
    ? { label: t("connections.sendAddress"), kind: "ip_cidr", value: host }
    : { label: t("connections.sendSite"), kind: "domain_suffix", value: host, site: siteOf(host) };

/** What a rule can send elsewhere: where the connection goes, and the program that made it. */
export function subjects(c: Connection): Subject[] {
  const host = hostOf(c);
  return [
    whereTo(host),
    // With the helpers of the app, which often are what connects.
    ...(c.process ? [{ label: t("connections.sendApp"), kind: "process_name", value: c.app || c.process }] : []),
  ];
}

/** The time of a rule that is only to try something. */
const HOUR = 60;

export function sendTo(subject: Subject, onDone?: () => void): MenuItem[] {
  const ways = (value: string, minutes?: number) =>
    targets().map((t) => ({
      label: targetName(t),
      onSelect: () => {
        void addRule({ condition: { kind: subject.kind, value }, target: t, minutes });
        onDone?.();
      },
    }));
  return [
    ...ways(subject.value),
    { type: "separator" },
    { label: t("connections.oneHour"), submenu: ways(subject.value, HOUR) },
    ...(subject.site
      ? [{ label: t("connections.sendWholeSite", { site: subject.site }), submenu: ways(subject.site) }]
      : []),
  ];
}
