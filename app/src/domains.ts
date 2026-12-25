// The site that a host belongs to.

/** What stands before the letters of a country and is no site yet, as in `example.com.cn`. */
const SECOND = /^(com|net|org|gov|edu|co|ac|or|ne|go|gob|mil)$/;

/** `example.com` for `cdn.a.example.com`; empty when the host is no part of anything wider. */
export function siteOf(host: string): string {
  const parts = host.split(".");
  const isCountry = parts.at(-1)?.length === 2 && SECOND.test(parts.at(-2) ?? "");
  const length = isCountry ? 3 : 2;
  return parts.length > length ? parts.slice(-length).join(".") : "";
}
