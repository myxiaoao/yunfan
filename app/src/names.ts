// What the window calls the ways the kernel has names of its own for.
const NAMES: Record<string, string> = { DIRECT: "直连", REJECT: "拦截" };

export const targetName = (target: string) => NAMES[target] ?? target;
