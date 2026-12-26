// What a search finds: `chrome -google` is what has the one word and not the other.

/** Whether a text has all words of `query`, but none that starts with a minus. */
export function matches(text: string, query: string): boolean {
  const all = text.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter((word) => word !== "" && word !== "-")
    .every((word) => (word.startsWith("-") ? !all.includes(word.slice(1)) : all.includes(word)));
}

/** The names of fields in either language: a search is typed by hand. */
const FIELDS: Record<string, string> = {
  app: "app",
  软件: "app",
  node: "node",
  节点: "node",
  rule: "rule",
  规则: "rule",
  host: "host",
  目标: "host",
  net: "net",
  协议: "net",
};
/** A word, or several in quotes, which may be for one field and may begin with a minus. */
const TERM = /(-?)(?:([\p{L}]+):)?(?:"([^"]*)"?|(\S+))/gu;

/** The same for something with fields, as `app:curl -node:"HK 01"`. What names no field is looked for in all. */
export function matchesFields(fields: Record<string, string>, query: string): boolean {
  const all = Object.values(fields).join("\n").toLowerCase();
  return [...query.toLowerCase().matchAll(TERM)].every(([whole, minus, name, quoted, word]) => {
    const field = FIELDS[name ?? ""];
    // `localhost:80` only looks like one.
    const value = field || !name ? (quoted ?? word ?? "") : whole.slice(minus!.length);
    return value === "" || !!minus !== (field ? fields[field]!.toLowerCase() : all).includes(value);
  });
}

/** What finds this in a field, whatever is in it. */
export const inField = (field: string, value: string) =>
  `${field}:${/[\s"]/.test(value) ? `"${value.replaceAll('"', "")}"` : value}`;
