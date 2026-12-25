// Tells once of what will need the user: subscriptions that end or fail, and rule sets that fail.
import { cleanup, Storage } from "nsh";
import { RuleSets, Subscriptions, type RuleSet, type Subscription } from "app-native";
import { bytes, date } from "./format";
import type { Page } from "./navigation";
import { notify } from "./notify";
import { ruleSets } from "./rule-sets";
import { subscriptions } from "./subscriptions";

/** A download that failed once may only have met a bad moment. */
const MAX_FAILURES = 3;
/** The downloads that are due as the app opens come first. */
const FIRST_LOOK_MS = 2 * 60_000;
const LOOK_MS = 60 * 60_000;
const DAY_MS = 24 * 60 * 60_000;
const EXPIRES_SOON_MS = 3 * DAY_MS;
const NEARLY_USED = 0.9;
/** Where what was told is stored, so a restart does not tell it again. */
const TOLD = "reminders.told";

interface Reminder {
  /** Another key is news: a new end, or a new allowance. */
  key: string;
  text: string;
  isFailure?: boolean;
}

export const isNearlyUsed = (s: Subscription) => !!s.total && s.used != null && s.used >= s.total * NEARLY_USED;

/** What the user should know about a subscription in use. */
export function remindersOf(s: Subscription): Reminder[] {
  if (!s.enabled) return [];
  const found: Reminder[] = [];
  if (s.failures >= MAX_FAILURES)
    found.push({ key: `failing ${s.id}`, text: `连续 ${s.failures} 次更新失败`, isFailure: true });
  if (s.expire != null && s.expire <= Date.now())
    found.push({ key: `ended ${s.id} ${s.expire}`, text: `已在 ${date(s.expire)} 到期` });
  else if (s.expire != null && s.expire - Date.now() <= EXPIRES_SOON_MS)
    found.push({ key: `ends ${s.id} ${s.expire}`, text: `${date(s.expire)} 到期` });
  if (isNearlyUsed(s))
    found.push({ key: `used ${s.id} ${s.total}`, text: `流量还剩 ${bytes(Math.max(0, s.total! - s.used!))}` });
  return found;
}

/** What needs the user on a page, for the sidebar to point there; empty when nothing does. */
export function attentionOn(page: Page): string {
  if (page === "subscriptions")
    return subscriptions()
      .flatMap((s) => remindersOf(s).map((r) => `${s.name} ${r.text}`))
      .join("；");
  const failing = page === "rules" ? failingSets(ruleSets()) : 0;
  return failing ? `${failing} 个规则集连续更新失败` : "";
}

const failingSets = (sets: RuleSet[]) => sets.filter((s) => s.failures >= MAX_FAILURES).length;

/** Looks now and then while the caller lives: an end comes nearer without any change. */
export function keepReminding() {
  const look = () => void remind().catch(() => {});
  const first = setTimeout(look, FIRST_LOOK_MS);
  const timer = setInterval(look, LOOK_MS);
  cleanup(() => {
    clearTimeout(first);
    clearInterval(timer);
  });
}

async function remind() {
  const [listed, sets, stored] = await Promise.all([Subscriptions.list(), RuleSets.list(), Storage.getItem(TOLD)]);
  const told = stored ? (JSON.parse(stored) as string[]) : [];
  const tell = (id: string, title: string, reminders: Reminder[]) => {
    const news = reminders.filter((r) => !told.includes(r.key)).map((r) => r.text);
    if (news.length) notify(title, news.join("；"), id);
    return reminders.map((r) => r.key);
  };
  const keys = listed.flatMap((s) => tell(`subscription-${s.id}`, `订阅「${s.name}」`, remindersOf(s)));
  const failing = failingSets(sets);
  if (failing) {
    const text = `${failing} 个规则集连续更新失败，仍在使用之前的版本`;
    keys.push(...tell("rule-sets", "规则集没有更新", [{ key: "rule-sets", text }]));
  }
  // What is over is forgotten, so it is told when it comes again.
  await Storage.setItem(TOLD, JSON.stringify(keys));
}
