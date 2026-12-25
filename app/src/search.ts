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
