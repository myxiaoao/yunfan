// Making and changing policy groups.
import { Policies, Rules, type Policy } from "app-native";
import { newDraft } from "./drafts";
import { t } from "./i18n";
import { message, refreshGroups } from "./kernel";
import { state } from "./state";

const words = (names: string, codes: string) => `(?:${names}|(?<![a-z])(?:${codes})(?![a-z]))`;
/** What the nodes of a place are called. */
export const REGIONS: { country: string; pattern: string }[] = [
  { country: "HK", pattern: words("香港|🇭🇰|hong ?kong", "hk") },
  { country: "TW", pattern: words("台湾|臺灣|🇹🇼|taiwan", "tw") },
  { country: "JP", pattern: words("日本|东京|大阪|🇯🇵|japan|tokyo|osaka", "jp") },
  { country: "SG", pattern: words("新加坡|狮城|🇸🇬|singapore", "sg") },
  { country: "US", pattern: words("美国|洛杉矶|硅谷|🇺🇸|united states|los angeles", "us|usa") },
  { country: "KR", pattern: words("韩国|首尔|🇰🇷|korea|seoul", "kr") },
  { country: "GB", pattern: words("英国|伦敦|🇬🇧|britain|london", "uk|gb") },
  { country: "DE", pattern: words("德国|法兰克福|🇩🇪|germany|frankfurt", "de") },
];
const ANY_CASE = "(?i)";

/** Who chooses the member of a group: the user, or the app by delay or by download. */
export type Choice = "user" | "delay" | "speed";

/** A group while it changes. */
export interface Draft {
  /** The name it had, or `null` for a new one. */
  old: string | null;
  name: string;
  choice: Choice;
  members: string[];
  hasNodes: boolean;
  /** Places, as two letters each. A node of any of them, or one that `keyword` finds, is in. */
  regions: string[];
  keyword: string;
  /** Whether `keyword` minds the case, as one from another app can. */
  mindsCase: boolean;
  subscriptions: string[];
  /** Where the nodes were found to come out, as two letters each. */
  countries: string[];
  /** The services that all have to work there. */
  services: string[];
  /** Whether its traffic only ever goes through a node. */
  locked: boolean;
}

const NEW: Draft = {
  old: null,
  name: "",
  choice: "user",
  members: [],
  hasNodes: true,
  regions: [],
  keyword: "",
  mindsCase: false,
  subscriptions: [],
  countries: [],
  services: [],
  locked: false,
};

const form = newDraft<Draft>((d) => (d.old ? t("policies.group", { name: d.old }) : t("policies.newGroup")));
export const { now: draft, change: changeDraft, leave: leaveDraft, close: closeDraft } = form;
/** What a group can hold besides nodes. */
const [candidates, setCandidates] = state<string[]>([]);
const [savingPolicy, setSavingPolicy] = state(false);
/** The group the page shows in full, or empty for the one that decides where most of the traffic goes. */
const [shownGroup, showGroup] = state("");
export { showGroup, shownGroup };
/** Why the last action failed, and whether it was the change of `draft`. */
const [policyProblem, setPolicyProblem] = state<{ inDraft: boolean; text: string } | null>(null);
export { candidates, policyProblem, savingPolicy };

/** The filter of a draft as the kernel's config has it. */
export function patternOf(of: Pick<Draft, "regions" | "keyword" | "mindsCase">): string {
  const places = REGIONS.filter((r) => of.regions.includes(r.country)).map((r) => r.pattern);
  const all = [...places, of.keyword.trim()].filter((p) => p !== "").join("|");
  // The places are written in small letters.
  const minds = of.mindsCase && places.length === 0;
  return all && !minds && !all.startsWith(ANY_CASE) ? ANY_CASE + all : all;
}

/** The places of a filter, and what is left of it. */
export function partsOf(pattern: string): Pick<Draft, "regions" | "keyword" | "mindsCase"> {
  let rest = pattern.startsWith(ANY_CASE) ? pattern.slice(ANY_CASE.length) : pattern;
  const regions: string[] = [];
  for (const { country, pattern: place } of REGIONS) {
    if (rest !== place && !rest.startsWith(`${place}|`)) continue;
    regions.push(country);
    rest = rest.slice(place.length + 1);
  }
  // One that minds the case is the user's own, and stays as it is.
  const mindsCase = pattern !== "" && !pattern.startsWith(ANY_CASE);
  return mindsCase ? { regions: [], keyword: pattern, mindsCase } : { regions, keyword: rest, mindsCase };
}

/** Opens the editor for the group of this name, or for a new one. One with something changed in it is
 * not closed without asking. */
export async function editPolicy(name: string | null) {
  const now = draft();
  if ((now && now.old === name) || !(await leaveDraft())) return;
  setPolicyProblem(null);
  try {
    const [policies, targets] = await Promise.all([Policies.list(), Rules.targets()]);
    const policy = policies.find((p) => p.name === name);
    setCandidates(targets.filter((t) => t !== "REJECT" && t !== name));
    await form.open(policy ? draftOf(policy) : NEW);
  } catch (e) {
    setPolicyProblem({ inDraft: false, text: message(e) });
  }
}

const draftOf = (policy: Policy): Draft => ({
  old: policy.name,
  name: policy.name,
  choice: policy.choice as Choice,
  members: policy.members,
  hasNodes: policy.nodes != null,
  ...partsOf(policy.nodes?.pattern ?? ""),
  subscriptions: policy.nodes?.subscriptions ?? [],
  countries: policy.nodes?.countries ?? [],
  services: policy.nodes?.services ?? [],
  locked: policy.locked,
});

export async function savePolicy() {
  await form.save(
    async (now) => {
      const isSaved = await act(true, () => save(now));
      if (isSaved) showGroup(now.name.trim());
      return isSaved;
    },
    (sent) => ({ old: sent.name.trim() }),
  );
}

function save(now: Draft) {
  const { old, name, choice, members, hasNodes, subscriptions, countries, services, locked } = now;
  const nodes = hasNodes ? { pattern: patternOf(now), subscriptions, countries, services } : null;
  return Policies.save(old, { name, choice, members, nodes, locked });
}

/** Lets these groups choose from all nodes too; whether it could. */
export const addNodes = (names: string[]) => act(false, () => Policies.addNodes(names));

export const removePolicy = (name: string) => act(false, () => Policies.remove(name));

async function act(inDraft: boolean, action: () => Promise<unknown>): Promise<boolean> {
  if (savingPolicy()) return false;
  setSavingPolicy(true);
  setPolicyProblem(null);
  try {
    await action();
    return true;
  } catch (e) {
    setPolicyProblem({ inDraft, text: message(e) });
    return false;
  } finally {
    await refreshGroups();
    setSavingPolicy(false);
  }
}
