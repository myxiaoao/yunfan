// Tells once of what will need the user: subscriptions that end or fail, rule sets and backups that fail, and a
// Tailscale network that wants another login.
import { cleanup, Storage } from "nsh";
import { RuleSets, Subscriptions, Webdav, type RuleSet, type Subscription } from "app-native";
import { bytes, date } from "./format";
import { counted, t } from "./i18n";
import type { Page } from "./navigation";
import { notify } from "./notify";
import { ruleSets } from "./rule-sets";
import { subscriptions } from "./subscriptions";
import { loginEnds, loginNeeds, lookAtOwnDevice, lookAtTailnet, tailnetNeeds } from "./tailscale";

/** A download that failed once may only have met a bad moment. */
const MAX_FAILURES = 3;
/** The downloads that are due as the app opens come first. */
const FIRST_LOOK_MS = 2 * 60_000;
const LOOK_MS = 60 * 60_000;
const DAY_MS = 24 * 60 * 60_000;
const EXPIRES_SOON_MS = 3 * DAY_MS;
const NEARLY_USED = 0.9;
const RUNS_OUT_SOON_MS = 7 * DAY_MS;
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
    found.push({ key: `failing ${s.id}`, text: t("reminders.failures", { times: s.failures }), isFailure: true });
  if (s.expire != null && s.expire <= Date.now())
    found.push({ key: `ended ${s.id} ${s.expire}`, text: t("reminders.expired", { date: date(s.expire) }) });
  else if (s.expire != null && s.expire - Date.now() <= EXPIRES_SOON_MS)
    found.push({ key: `ends ${s.id} ${s.expire}`, text: t("reminders.expires", { date: date(s.expire) }) });
  if (isNearlyUsed(s))
    found.push({
      key: `used ${s.id} ${s.total}`,
      text: t("reminders.left", { traffic: bytes(Math.max(0, s.total! - s.used!)) }),
    });
  else if (s.runsOut != null && s.runsOut - Date.now() <= RUNS_OUT_SOON_MS)
    found.push({ key: `runs out ${s.id} ${s.total}`, text: t("reminders.runsOut", { date: date(s.runsOut) }) });
  return found;
}

/** What needs the user on a page, for the sidebar to point there; empty when nothing does. */
export function attentionOn(page: Page): string {
  if (page === "subscriptions")
    return subscriptions()
      .flatMap((s) => remindersOf(s).map((r) => t("common.because", { what: s.name, why: r.text })))
      .join(t("common.semicolon"));
  if (page === "settings") return tailnetNeeds();
  const failing = page === "rules" ? failingSets(ruleSets()) : 0;
  return failing ? t("reminders.sets", { sets: counted("ruleSet", failing) }) : "";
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
    if (news.length) notify(title, news.join(t("common.semicolon")), id);
    return reminders.map((r) => r.key);
  };
  const keys = listed.flatMap((s) =>
    tell(`subscription-${s.id}`, t("reminders.subscription", { name: s.name }), remindersOf(s)),
  );
  const failing = failingSets(sets);
  if (failing) {
    const text = t("reminders.setsDetail", { sets: counted("ruleSet", failing) });
    keys.push(...tell("rule-sets", t("reminders.setsTitle"), [{ key: "rule-sets", text }]));
  }
  const server = await Webdav.get().catch(() => null);
  if (server?.error && server.failures >= MAX_FAILURES)
    keys.push(...tell("webdav", t("webdav.reminder"), [{ key: "webdav", text: server.error }]));
  // A login ends after some months, and the kernel runs all the time.
  await lookAtTailnet();
  await lookAtOwnDevice();
  // The ports have notifications of their own.
  const needs = loginNeeds();
  const ends = loginEnds();
  // The day is part of it: the next login ends too.
  const need = {
    key: `tailscale ${ends}`,
    text: ends ? t("tailscale.endsDetail", { date: ends }) : t("reminders.tailscale"),
  };
  if (needs) keys.push(...tell("tailscale", needs, [need]));
  // What is over is forgotten, so it is told when it comes again.
  await Storage.setItem(TOLD, JSON.stringify(keys));
}
