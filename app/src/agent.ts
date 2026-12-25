// The command line and AI tools, which ask the app as far as the user allows.
import { cleanup } from "nsh";
import { Agent } from "app-native";
import { message, refreshGroups } from "./kernel";
import { reloadRules } from "./rules";
import { settings } from "./settings";
import { state } from "./state";

const LOOK_MS = 1000;

/** The last thing that was changed by one, and when. */
const [lastDone, setLastDone] = state<{ what: string; at: number } | null>(null);
/** What came of installing the command. */
const [installNote, setInstallNote] = state<{ text: string; isProblem: boolean } | null>(null);
export { installNote, lastDone };

/** Answers them while the caller lives, and shows what they changed. */
export function keepAnswering() {
  void Agent.listen().catch((e) => setInstallNote({ text: message(e), isProblem: true }));
  const timer = setInterval(async () => {
    if (settings().agent === "off") return;
    const what = (await Agent.done().catch(() => [])).at(-1);
    if (!what) return;
    setLastDone({ what, at: Date.now() });
    void refreshGroups();
    void reloadRules();
  }, LOOK_MS);
  cleanup(() => clearInterval(timer));
}

export async function installCommand() {
  setInstallNote(null);
  try {
    const path = await Agent.install();
    setInstallNote({ text: `已安装到 ${path}。在终端输入 yunfan help 查看用法。`, isProblem: false });
  } catch (e) {
    setInstallNote({ text: message(e), isProblem: true });
  }
}

/** Tells Claude Code of the MCP server. */
export const MCP_COMMAND = "claude mcp add --scope user yunfan -- ~/.local/bin/yunfan mcp";
