// What lists of groups leave out, so what there is to choose stays in sight.
import type { Group, Member } from "app-native";
import { groups } from "./kernel";

/** Fewer groups than this show one by one, though they are all alike. */
const MIN_FOLDED = 3;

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

/** The fastest first, then those that do not answer, then those that are not tested. */
export function rank(member: Member): number {
  if (member.delay == null) return Infinity;
  return member.delay || Number.MAX_SAFE_INTEGER;
}

/** At most `limit` members of a group: other groups, the one in use, and the fastest nodes. */
export function shortList(group: Group, limit: number): Member[] {
  if (group.members.length <= limit) return group.members;
  const isFirst = (m: Member) => m.name === group.now || groups().some((g) => g.name === m.name);
  const first = group.members.filter(isFirst);
  const nodes = group.members.filter((m) => !isFirst(m)).sort((a, b) => rank(a) - rank(b));
  return [...first, ...nodes].slice(0, limit);
}
