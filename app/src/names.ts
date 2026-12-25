// What the window calls the ways the kernel has names of its own for.
const NAMES: Record<string, string> = { DIRECT: "直连", REJECT: "拦截", "NO-NODE": "没有节点" };

/** What a group without any node holds: it refuses connections. */
export const NOWHERE = "NO-NODE";

export const targetName = (target: string) => NAMES[target] ?? target;
