// Lets pages open only while this profile comes out in the country the user chose.
//
// A rule that stays blocks everything, and one that the browser forgets as it closes lets it through
// again. So a browser that starts, or a check that never ran, opens nothing.
import { exit, mark, saved, say, turnOn } from "./route.js";

const ALARM = "exit";
/** The shortest time a browser takes for something that repeats is half of this. */
const EVERY_MINUTES = 1;
const RETRY_MS = 2000;
const ALL = [
  "main_frame",
  "sub_frame",
  "stylesheet",
  "script",
  "image",
  "font",
  "object",
  "xmlhttprequest",
  "ping",
  "media",
  "websocket",
  "webtransport",
  "webbundle",
  "other",
];
/** What does not go through the port, which is what `LOCAL` of route.js names: names without a dot and networks of the
 * house, and `.local`, for which there is another rule. Whole addresses: a public site can have a name that begins like
 * one, or be behind one that is a user, as in `https://10.0.0.1:x@site.example/`. Two, as Chrome takes none that needs
 * more than 2 KB. */
export const LOCAL = [
  String.raw`^\w+://[\w-]+(:\d+)?(/|$)`,
  String.raw`^\w+://(127(\.\d+){3}|10(\.\d+){3}|(192\.168|169\.254)(\.\d+){2}|172\.(1[6-9]|2\d|3[01])(\.\d+){2})(:\d+)?(/|$)`,
];
const BLOCK = [
  { id: 1, priority: 1, action: { type: "block" }, condition: { resourceTypes: ALL } },
  // What the check itself asks, and what does not go through the port.
  { id: 2, priority: 2, action: { type: "allow" }, condition: { urlFilter: "|https://www.cloudflare.com/cdn-cgi/trace|", resourceTypes: ALL } },
  { id: 3, priority: 2, action: { type: "allow" }, condition: { regexFilter: LOCAL[0], resourceTypes: ALL } },
  { id: 4, priority: 2, action: { type: "allow" }, condition: { regexFilter: LOCAL[1], resourceTypes: ALL } },
  { id: 5, priority: 2, action: { type: "allow" }, condition: { requestDomains: ["local"], resourceTypes: ALL } },
];
const PASS = { id: 1, priority: 3, action: { type: "allow" }, condition: { resourceTypes: ALL } };

const rules = chrome.declarativeNetRequest;
const setBlock = (on) => rules.updateDynamicRules({ removeRuleIds: BLOCK.map((r) => r.id), addRules: on ? BLOCK : [] });
const setPass = (on) => rules.updateSessionRules({ removeRuleIds: [PASS.id], addRules: on ? [PASS] : [] });

/** Chooses the country pages may open from; an empty one lets them open from anywhere. */
export async function setCountry(country) {
  await chrome.storage.local.set({ country });
  return check();
}

const isGuarded = ({ on, country }) => on && country !== "";

/** Lets pages open from anywhere. */
async function open() {
  await Promise.all([setBlock(false), setPass(false), chrome.alarms.clear(ALARM)]);
  await mark("");
}

/** Looks where the profile comes out, and opens or closes it to pages. Gives what was found:
 * `{ ip, country }`, with `isWrong` when that is another country, or nothing when it cannot tell. */
export async function check() {
  const asked = await saved();
  const { country } = asked;
  const guards = isGuarded(asked);
  // Closed before the look: what changed may have changed the exit. Opened before it too: it takes long when
  // nothing answers. A popup that is closed meanwhile takes its look with it, and the alarm makes up for that.
  if (guards) await Promise.all([setBlock(true), chrome.alarms.create(ALARM, { periodInMinutes: EVERY_MINUTES })]);
  else await open();
  const found = await exit().catch(() => pause(RETRY_MS).then(exit).catch(() => null));
  // Another port or country was chosen meanwhile, of which this look says nothing.
  const now = await saved();
  if (Object.keys(asked).some((key) => now[key] !== asked[key])) return check();
  if (!guards) return found;
  const isRight = found?.country === country;
  await setPass(isRight);
  await mark(isRight ? "" : say("badge"));
  if (isRight) await reopen();
  return found && { ...found, isWrong: !isRight };
}

/** Sends the profile through another port. Pages wait for the look at where that comes out. */
export async function goThrough(port) {
  const guards = (await saved()).country !== "";
  if (guards) await Promise.all([setBlock(true), setPass(false)]);
  await turnOn(port);
  // A look at the port before may just have ended.
  if (guards) await setPass(false);
}

const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** The tabs whose page was held back. */
async function held() {
  const { tabs = [] } = await chrome.storage.session.get("tabs");
  return tabs;
}

async function hold({ tabId, frameId, error }) {
  if (frameId !== 0 || !error.includes("ERR_BLOCKED_BY_CLIENT")) return;
  if ((await saved()).country) await chrome.storage.session.set({ tabs: [...new Set([...(await held()), tabId])] });
}

async function reopen() {
  const tabs = await held();
  await chrome.storage.session.set({ tabs: [] });
  // One may be closed by now.
  await Promise.all(tabs.map((id) => chrome.tabs.reload(id).catch(() => {})));
}

/** Without a country to keep to there is nobody to tell where it comes out. */
const checkIfGuarded = async () => (isGuarded(await saved()) ? check() : open());

/** To be called each time the background starts. */
export function listen() {
  chrome.runtime.onStartup.addListener(checkIfGuarded);
  chrome.runtime.onInstalled.addListener(checkIfGuarded);
  chrome.alarms.onAlarm.addListener(check);
  chrome.webNavigation.onErrorOccurred.addListener(hold);
}
