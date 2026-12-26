// The way of this browser profile: all through one local port, or as the system has it.

/** What stays off the proxy: this Mac and the local network. `localhost` always does. */
const LOCAL = ["<local>", "*.local", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16"];
const TRACE = "https://www.cloudflare.com/cdn-cgi/trace";
const PATIENCE_MS = 10_000;

/** A text of `_locales`, in the browser's language. */
export const say = (key, ...values) => chrome.i18n.getMessage(key, values.map(String));

export const isPort = (port) => Number.isInteger(port) && port >= 1024 && port <= 65535;

/** What the user chose. `country` is the only one pages may open from, or empty. */
export async function saved() {
  const { port = 7901, on = false, country = "" } = await chrome.storage.local.get(["port", "on", "country"]);
  return { port, on, country };
}

/** Why the way cannot be set here, or an empty text. */
export async function obstacle() {
  const { levelOfControl } = await chrome.proxy.settings.get({});
  if (levelOfControl === "controlled_by_other_extensions") return say("otherExtension");
  if (levelOfControl === "not_controllable") return say("managed");
  return "";
}

/** Sends everything through the port. When nothing listens there pages fail, and take no other way. */
export async function turnOn(port) {
  if (!isPort(port)) throw new Error(say("badPort"));
  const singleProxy = { scheme: "socks5", host: "127.0.0.1", port };
  const value = { mode: "fixed_servers", rules: { singleProxy, bypassList: LOCAL } };
  await chrome.proxy.settings.set({ value, scope: "regular" });
  // Calls would tell the real address around the proxy.
  await chrome.privacy.network.webRTCIPHandlingPolicy.set({ value: "disable_non_proxied_udp" });
  await chrome.storage.local.set({ port, on: true });
}

export async function turnOff() {
  await chrome.proxy.settings.clear({ scope: "regular" });
  await chrome.privacy.network.webRTCIPHandlingPolicy.clear({});
  await chrome.storage.local.set({ on: false });
}

/** Shows the port on the button, so a window tells which way it goes, or `problem` in its place. */
export async function mark(problem) {
  const { port, on } = await saved();
  await chrome.action.setBadgeBackgroundColor({ color: problem ? "#b91c1c" : "#525252" });
  await chrome.action.setBadgeText({ text: problem || (on ? String(port) : "") });
}

/** Where pages come out now: `{ ip, country }`. */
export async function exit() {
  const answer = await fetch(TRACE, { cache: "no-store", credentials: "omit", signal: AbortSignal.timeout(PATIENCE_MS) });
  const fields = new Map((await answer.text()).split("\n").map((line) => line.split("=", 2)));
  if (!answer.ok || !fields.get("ip")) throw new Error(say("noExit"));
  return { ip: fields.get("ip"), country: fields.get("loc") ?? "" };
}
