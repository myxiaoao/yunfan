// The words of the interface, which are in `locales/`, and the language they are in.
import { t, type TranslationKey } from "nsh/i18n";

export { t, type TranslationKey };

/** The language in use: the first of the user's that there are words in, or the one chosen here. */
export const language = () => t("common.language") as "en" | "zh";

type Counted<K> = K extends `count.${infer Noun}.one` ? Noun : never;

/** `1 node`, `12 nodes`: how many there are of something. */
export const counted = (noun: Counted<TranslationKey>, n: number) =>
  t(`count.${noun}.${n === 1 ? "one" : "other"}`, { n });

/** Names in a row, as `A, B`. */
export const listed = (names: string[]) => names.join(t("common.comma"));

/** What there is to say, one after the other; what is empty is left out. */
export const clauses = (parts: string[]) => parts.filter((p) => p !== "").join(t("common.clause"));
