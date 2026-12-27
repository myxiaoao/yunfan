// The command line and AI tools, which ask the app as far as the user allows.
import { cleanup } from "nsh";
import { focusedWindow } from "nsh/desktop";
import { Agent, type Proposal } from "app-native";
import { counted, t } from "./i18n";
import { message } from "./kernel";
import { notify } from "./notify";
import { tellOfAgent } from "./rules";
import { settings } from "./settings";
import { state } from "./state";
import { reloadAll } from "./subscriptions";

const LOOK_MS = 1000;

/** How many of the last changes are listed. */
const KEPT = 10;

/** What was changed by them since the app opened, and when, the last first. */
const [done, setDone] = state<{ what: string; at: number }[]>([]);
/** Changes of the rules that wait for the user. */
const [proposal, setProposal] = state<Proposal | null>(null);
/** Why they could not be made. */
const [proposalProblem, setProposalProblem] = state("");
const [deciding, setDeciding] = state(false);
/** What came of installing the command. */
const [installNote, setInstallNote] = state<{ text: string; isProblem: boolean } | null>(null);
export { deciding, done, installNote, proposal, proposalProblem };

/** Answers them while the caller lives, and shows what they changed. */
export function keepAnswering() {
  void Agent.listen().catch((e) => setInstallNote({ text: message(e), isProblem: true }));
  const timer = setInterval(async () => {
    if (settings().agent === "off") return;
    await lookForProposal();
    const news = await Agent.done().catch(() => []);
    if (!news.length) return;
    setDone([...news.reverse().map((what) => ({ what, at: Date.now() })), ...done()].slice(0, KEPT));
    void reloadAll();
  }, LOOK_MS);
  cleanup(() => clearInterval(timer));
}

async function lookForProposal() {
  const next = await Agent.proposal().catch(() => null);
  // The one in sight stays, or the user would agree to another than they read. When it is void by then, that is
  // said as they do.
  if (deciding() || proposal()) return;
  // One that failed waits no more, but the user has yet to read why.
  if (!next && proposalProblem()) return;
  setProposalProblem("");
  setProposal(next);
  if (next && !focusedWindow())
    notify(t("agent.wants"), t("agent.wantsDetail", { changes: counted("change", next.changes.length) }), "agent");
}

/** Makes the changes in sight, or turns them down. */
export async function decide(agrees: boolean) {
  const now = proposal();
  if (!now || deciding()) return;
  setDeciding(true);
  setProposalProblem("");
  try {
    await Agent.decide(now.id, agrees);
    setProposal(null);
    if (agrees) tellOfAgent(now.changes.length, undo);
  } catch (e) {
    setProposalProblem(message(e));
  } finally {
    setDeciding(false);
    void reloadAll();
  }
}

/** Closes one that could not be made: it waits no more. */
export const dismissProposal = () => setProposal(null);

const undo = () => Agent.undo();

export async function installCommand() {
  setInstallNote(null);
  try {
    const path = await Agent.install();
    setInstallNote({ text: t("agent.installed", { path }), isProblem: false });
  } catch (e) {
    setInstallNote({ text: message(e), isProblem: true });
  }
}

/** Tells Claude Code of the MCP server. */
export const MCP_COMMAND = "claude mcp add --scope user yunfan -- ~/.local/bin/yunfan mcp";
