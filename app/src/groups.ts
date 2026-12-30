// What lists of groups leave out, so what there is to choose stays in sight.
import type { Group, Member } from "app-native";
import { t } from "./i18n";
import { groups, mainWay } from "./kernel";
import { isWithoutNode, NOWHERE, targetName } from "./names";
import { subscriptions } from "./subscriptions";
import type { Way } from "./ui/way";

/** Fewer groups than this show one by one, though they are all alike. */
const MIN_FOLDED = 3;
/** What stands between the name of a subscription and that of its node. */
const NODE_MARK = " / ";

/** Whether a group is as it came, with its first choice, which is another group: nothing to look at.
 * One that others follow is the place to choose, so it stays. */
function isAlike(group: Group): boolean {
  const followed = groups().some((g) => g.selectable && g.now === group.name);
  const leadsOn = groups().some((g) => g.name === group.now);
  return group.selectable && !followed && leadsOn && group.now === group.members[0]?.name;
}

/** The groups that use their default, when there are enough of them to stand as one. */
export function alikeGroups(): Group[] {
  const found = groups().filter(isAlike);
  return found.length >= MIN_FOLDED ? found : [];
}

/** Whether the user chooses in a group among other groups only, though there are nodes. */
export function lacksNodes(group: Group): boolean {
  const hasSome = subscriptions().some((s) => s.enabled && s.nodes.some((n) => !n.issue));
  return hasSome && group.selectable && !group.takesNodes;
}

/** Milliseconds of the last test of a node, 0 without an answer; `undefined` before any. */
export const delayOf = (node: string) =>
  groups()
    .flatMap((g) => g.members)
    .find((m) => m.name === node && m.delay != null)?.delay;

/** Whether some keep what rules send them in every mode. */
export const hasLocked = () => groups().some((g) => g.locked);

export const isNode = (member: Member) => member.name.includes(NODE_MARK);

/** Other groups and the direct way first, as they are. Then the fastest, then those that do not answer,
 * then those that are not tested. */
function rank(member: Member): number {
  if (!isNode(member)) return -1;
  if (member.delay == null) return Infinity;
  return member.delay || Number.MAX_SAFE_INTEGER;
}

/** The nodes of a group that did not answer the last test, but for the one in use. None when no node
 * answers: that is the network, and says nothing of them. */
function silentNodes(group: Group): string[] {
  const nodes = group.members.filter(isNode);
  if (nodes.every((n) => n.delay === 0)) return [];
  return nodes.filter((n) => n.delay === 0 && n.name !== group.now).map((n) => n.name);
}

/** Why a node cannot answer, or empty: no test and no other network changes that. */
export function whyOf(member: Member): string {
  if (member.problem === "ipv4") return t("groups.noIpv4");
  return member.problem === "unknown" ? t("groups.noName") : "";
}

/** The members a group shows until all are asked for. */
const FEW = 60;

/** The order the members of a group are shown in. */
export interface Order {
  /** What it was made by. */
  basis: string;
  names: string[];
  /** The nodes that did not answer by then. */
  silent: string[];
}

/** The order is still the one `before` under the pointer: delays also change by themselves, and only a test the
 * user sees, which `tested` counts, another order or other members sort again. */
export function orderOf(group: Group, byDelay: boolean, tested: number, before?: Order): Order {
  const { members } = group;
  const basis = JSON.stringify([byDelay, tested, members.map((m) => m.name)]);
  if (before?.basis === basis) return before;
  const sorted = byDelay ? [...members].sort((a, b) => rank(a) - rank(b)) : members;
  return { basis, names: sorted.map((m) => m.name), silent: silentNodes(group) };
}

/** What the user wants to see of a group. */
export interface Wish {
  /** Whether a member fits what they look for. */
  fits: (member: Member) => boolean;
  /** Whether they search, which finds the silent nodes too. */
  isSearch: boolean;
  /** Whether those are unfolded. */
  showSilent: boolean;
  /** Whether they asked for more than a few. */
  showAll: boolean;
}

/** The members of a group that are shown, of all that fit but for the silent ones that are folded away. */
export function arrange(group: Group, order: Order, wish: Wish): { shown: Member[]; all: Member[]; silent: Member[] } {
  const found = group.members.filter(wish.fits);
  // One that falls silent later stays in its place until the next order. One that answers comes back at once.
  const folded = silentNodes(group).filter((name) => order.silent.includes(name));
  const silent = wish.isSearch ? [] : found.filter((m) => folded.includes(m.name));
  const byName = new Map(found.filter((m) => wish.showSilent || !silent.includes(m)).map((m) => [m.name, m]));
  const all = order.names.flatMap((name) => byName.get(name) ?? []);
  if (wish.showAll || all.length <= FEW) return { shown: all, all, silent };
  const few = all.slice(0, FEW);
  const inUse = byName.get(group.now);
  // At its place after them, so the choice of another moves no more than this one.
  const shown = inUse && !few.includes(inUse) ? [...few.slice(0, -1), inUse] : few;
  return { shown, all, silent };
}

/** At most `limit` members of a group that can be used: those that are no nodes, the one in use, and the fastest nodes. */
export function shortList(group: Group, limit: number): Member[] {
  const silent = silentNodes(group);
  const usable = group.members.filter((m) => !silent.includes(m.name));
  if (usable.length <= limit) return usable;
  const isFirst = (m: Member) => m.name === group.now || !isNode(m);
  const first = usable.filter(isFirst);
  const nodes = usable.filter((m) => !isFirst(m)).sort((a, b) => rank(a) - rank(b));
  return [...first, ...nodes].slice(0, limit);
}

/** A member in two lines: its name, and the subscription it is from or the node it leads to. */
export function linesOf(name: string): { title: string; source: string } {
  if (isWithoutNode(name)) return { title: targetName(name), source: t("groups.direct") };
  if (name === NOWHERE) return { title: targetName(name), source: t("groups.refused") };
  const node = nodeBehind(name);
  if (node !== name) return { title: name, source: t("groups.now", { name: linesOf(node).title }) };
  return splitTag(name);
}

/** The name of a node and that of its subscription, also of one that is gone by now. */
export function splitTag(name: string): { title: string; source: string } {
  const at = name.indexOf(NODE_MARK);
  return at < 0 ? { title: name, source: "" } : { title: name.slice(at + NODE_MARK.length), source: name.slice(0, at) };
}

/** The nodes of one subscription. */
export interface Source {
  name: string;
  nodes: Member[];
}

/** The nodes among these by their subscriptions, both in the order they come. */
export function bySource(members: Member[]): Source[] {
  const found = new Map<string, Source>();
  for (const node of members.filter(isNode)) {
    const name = node.name.slice(0, node.name.indexOf(NODE_MARK));
    if (!found.has(name)) found.set(name, { name, nodes: [] });
    found.get(name)!.nodes.push(node);
  }
  return [...found.values()];
}

/** The group that decides which node most of the traffic goes through: the last on the way there that
 * leaves the choice to the user. */
export function decidingGroup(): Group | null {
  let found: Group | null = null;
  let at = groups().find((g) => g.name === mainWay());
  // As many steps as there are groups, in case they lead in a circle.
  for (let i = 0; at && i < groups().length; i++) {
    if (at.selectable) found = at;
    const { now } = at;
    at = groups().find((g) => g.name === now);
  }
  return found;
}

/** The node a group uses by way of others, or the name itself when it is no group. */
export function nodeBehind(name: string): string {
  let at = name;
  // As many steps as there are groups, in case they lead in a circle.
  for (let i = 0; i < groups().length; i++) {
    const next = groups().find((g) => g.name === at)?.now;
    if (!next) break;
    at = next;
  }
  return at;
}

/** Whether what is sent to this name goes through a node, straight on, or nowhere. */
export function kindOfWay(name: string): Way {
  const end = nodeBehind(name);
  if (isWithoutNode(end)) return "direct";
  return end === "REJECT" || end === NOWHERE ? "blocked" : "node";
}

/** The node most of the traffic goes through, with its delay; none while no group is known. */
export function currentNode(): Member | null {
  if (!groups().length) return null;
  const name = nodeBehind(mainWay());
  return (
    groups()
      .flatMap((g) => g.members)
      .find((m) => m.name === name) ?? { name }
  );
}
