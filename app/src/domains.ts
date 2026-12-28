// The site that a host belongs to.
import type { HostShare, Share } from "app-native";

/** What stands before the letters of a country and is no site yet, as in `example.com.cn`. */
const SECOND = /^(com|net|org|gov|edu|co|ac|or|ne|go|gob|mil)$/;

/** `example.com` for `cdn.a.example.com`; empty when the host is no part of anything wider. */
export function siteOf(host: string): string {
  const parts = host.split(".");
  const isCountry = parts.at(-1)?.length === 2 && SECOND.test(parts.at(-2) ?? "");
  const length = isCountry ? 3 : 2;
  return parts.length > length ? parts.slice(-length).join(".") : "";
}

export const isAddress = (host: string) => host.includes(":") || /^[\d.]+$/.test(host);

/** What moved to and from one site, and the node that took the most of it. */
export type SiteShare = Share & { node: string };

/** The sites behind hosts, the one that moved the most first. An address is a site of its own. */
export function sitesOf(hosts: HostShare[]): SiteShare[] {
  const sites = new Map<string, SiteShare & { most: number }>();
  const sum = (s: { upload: number; download: number }) => s.upload + s.download;
  for (const { host, node, upload, download } of hosts) {
    const name = isAddress(host) ? host : siteOf(host) || host;
    const site = sites.get(name) ?? { name, node, upload: 0, download: 0, most: 0 };
    site.upload += upload;
    site.download += download;
    // Parts of a site can go other ways, by rules of their own.
    if (upload + download > site.most) Object.assign(site, { node, most: upload + download });
    sites.set(name, site);
  }
  return [...sites.values()].sort((a, b) => sum(b) - sum(a));
}
