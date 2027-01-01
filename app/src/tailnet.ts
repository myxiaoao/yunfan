// The devices of the Tailscale network, how this Mac reaches them, and their connections.
import { Tailscale, type Connection, type TailnetDevice, type TailnetLink } from "app-native";
import { bytes, date, delayText, recent } from "./format";
import { clauses, t } from "./i18n";
import { message, snapshot } from "./kernel";
import { TAILSCALE } from "./names";
import { state } from "./state";

const [tailnetDevices, setTailnetDevices] = state<TailnetDevice[] | null>(null);
const [tailnetProblem, setTailnetProblem] = state("");
/** The last answer of each device by its name: `null` for none. One that is asked now has none here. */
const [links, setLinks] = state<Record<string, TailnetLink | null>>({});
const [asking, setAsking] = state<string[]>([]);
const [savingTarget, setSavingTarget] = state(false);
/** Whether this Mac can be reached by IPv6, or `null` before that is known. */
const [hasIpv6, setHasIpv6] = state<boolean | null>(null);
export const lookForIpv6 = async () => setHasIpv6(await Tailscale.hasIpv6().catch(() => null));
export { asking, links, savingTarget, tailnetDevices, tailnetProblem };

let isLoading = false;
export async function loadTailnetDevices() {
  // Many devices take longer than until the next look.
  if (isLoading) return;
  isLoading = true;
  try {
    setTailnetDevices(await Tailscale.devices());
    setTailnetProblem("");
  } catch (e) {
    setTailnetDevices(null);
    setTailnetProblem(message(e));
  } finally {
    isLoading = false;
  }
}

/** Where all that a device has go to the internet through this Mac goes; empty for the rules. */
export async function setDeviceTarget(name: string, target: string) {
  if (savingTarget()) return;
  setSavingTarget(true);
  try {
    await Tailscale.setTarget(name, target);
    await loadTailnetDevices();
  } catch (e) {
    setTailnetProblem(message(e));
  } finally {
    setSavingTarget(false);
  }
}

/** So many are asked at once. */
const AT_ONCE = 4;
/** Asks these devices for an answer, or all that are online, to see the way to them. */
export async function askDevices(names?: string[]) {
  const online = (tailnetDevices() ?? []).filter((d) => d.online && !d.own).map((d) => d.name);
  const wanted = (names ?? online).filter((name) => !asking().includes(name));
  setAsking([...asking(), ...wanted]);
  const rest = [...wanted];
  const next = async () => {
    for (let name = rest.shift(); name; name = rest.shift()) {
      const link = await Tailscale.ping(name).catch(() => null);
      setLinks({ ...links(), [name]: link });
      setAsking(asking().filter((n) => n !== name));
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, next));
}

/** The address of a pair with a port; one of IPv6 can be in brackets. */
const ipOf = (pair: string) => pair.slice(0, pair.lastIndexOf(":")).replace(/^\[|\]$/g, "");
/** What to call the device a connection is from; empty for another. */
export const tailnetDeviceAt = (source: string) =>
  tailnetDevices()?.find((d) => d.addresses.includes(ipOf(source)))?.title ?? "";

/** Whether a connection comes from a device of the network, and not from this Mac. */
export const isFromTailnet = (c: Connection) => tailnetDeviceAt(c.source) !== "";

/** Whether one of those is for this Mac, and does not only go through it: the kernel says so by its loopback address. */
export const isToThisMac = (c: Connection) => ["127.0.0.1", "::1"].includes(ipOf(c.host));

/** The open connections of a device, in both directions. */
export const connectionsOf = (d: TailnetDevice) =>
  d.own ? [] : snapshot().connections.filter((c) => d.addresses.includes(ipOf(c.source)) || leadsTo(c, d));

function leadsTo(c: Connection, d: TailnetDevice): boolean {
  if (c.chain[0] !== TAILSCALE) return false;
  const host = ipOf(c.host).toLowerCase();
  return d.addresses.includes(host) || d.addresses.includes(c.address) || [d.name, d.title].includes(host);
}

/** Those that go to the network, but to none of its devices: to a network that one of them shares. */
export function otherConnections(): Connection[] {
  const devices = tailnetDevices() ?? [];
  return snapshot().connections.filter((c) => c.chain[0] === TAILSCALE && !devices.some((d) => leadsTo(c, d)));
}

/** How this Mac reaches a device, in few words. */
export function linkText(d: TailnetDevice): string {
  if (d.own) return "";
  if (asking().includes(d.name)) return t("tailnet.asking");
  const link = links()[d.name];
  if (link === undefined || !d.online) return "";
  return link ? wayText(link) : t("tailnet.silent");
}

function wayText(link: TailnetLink): string {
  const delay = delayText(Math.max(1, Math.round(link.delay)));
  return link.direct ? t("tailnet.direct", { delay }) : t("tailnet.relayed", { relay: link.via, delay });
}

/** What can be done about a relay on the way to a device, or empty. A phone often answers only while it is connected. */
export function relayAdvice(d: TailnetDevice): string {
  const link = links()[d.name] ?? d.last?.link;
  if (d.own || !link || link.direct || hasIpv6() === null) return "";
  return hasIpv6() ? t("tailnet.relayDespiteIpv6") : t("tailnet.relayNoIpv6");
}

export function statusText(d: TailnetDevice): string {
  if (d.expired) return t("tailnet.expired");
  if (d.online) return t("tailnet.online");
  return d.seen ? t("tailnet.seen", { time: recent(Date.parse(d.seen)) }) : t("tailnet.offline");
}

const SYSTEMS: Record<string, string> = { linux: "Linux", windows: "Windows", android: "Android" };
/** The system of a device as its makers write it. */
export const systemOf = (d: TailnetDevice) => SYSTEMS[d.os] ?? d.os;

const DAY_MS = 24 * 60 * 60_000;
const SOON_MS = 14 * DAY_MS;
/** That the login of a device ends soon, or empty. */
export const endsSoon = (d: TailnetDevice) =>
  !d.expired && d.expires && Date.parse(d.expires) - Date.now() < SOON_MS
    ? t("tailnet.ends", { date: date(Date.parse(d.expires)) })
    : "";

/** What a device moved through this Mac today, in bytes. */
export const todayOf = (d: TailnetDevice) => (d.own ? 0 : d.todaySent + d.todayReceived);

/** All there is to say of a device, each with its name. What is not known is left out. */
export function factsOf(d: TailnetDevice): { name: string; value: string }[] {
  const link = links()[d.name];
  const isV6 = (address: string) => address.includes(":");
  return [
    { name: t("tailnet.status"), value: clauses([statusText(d), d.active ? t("tailnet.active") : ""]) },
    { name: t("tailnet.way"), value: clauses([linkText(d), link?.direct && d.online ? link.via : ""]) },
    { name: t("tailnet.last"), value: d.last ? clauses([wayText(d.last.link), recent(d.last.at)]) : "" },
    { name: "IPv4", value: d.addresses.filter((a) => !isV6(a)).join(" ") },
    { name: "IPv6", value: d.addresses.filter(isV6).join(" ") },
    { name: t("tailnet.domain"), value: d.name },
    { name: t("tailnet.host"), value: d.host },
    { name: t("tailnet.system"), value: systemOf(d) },
    { name: t("tailnet.user"), value: clauses([d.user, d.shared ? t("tailnet.shared") : ""]) },
    {
      name: t("tailnet.traffic"),
      value: d.own ? "" : t("tailnet.moved", { received: bytes(d.received), sent: bytes(d.sent) }),
    },
    {
      name: t("tailnet.today"),
      value: todayOf(d) ? t("connections.moved", { down: bytes(d.todayReceived), up: bytes(d.todaySent) }) : "",
    },
    {
      name: t("tailnet.login"),
      value: d.expires
        ? d.expired
          ? t("tailnet.expired")
          : t("tailnet.ends", { date: date(Date.parse(d.expires)) })
        : t("tailnet.endless"),
    },
    { name: t("tailnet.exit"), value: d.exit ? t("tailnet.exitOffered") : "" },
  ].filter((fact) => fact.value !== "");
}
