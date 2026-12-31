import { language, t } from "./i18n";
export function bytes(n: number): string {
  if (n < 1000) return `${n} B`;
  let value = n;
  for (const unit of ["KB", "MB", "GB"]) {
    value /= 1024;
    if (value < 1000) return `${value.toFixed(1)} ${unit}`;
  }
  return `${(value / 1024).toFixed(1)} TB`;
}

/** The same in a second. It changes all the time, so from a hundred on it does without the decimal. */
export function rate(n: number): string {
  if (!n) return "–";
  const [value, unit] = bytes(n).split(" ") as [string, string];
  return `${Number(value) < 100 ? value : Math.round(Number(value))} ${unit}/s`;
}

/** The same in the few letters the menu bar has room for, four at most: `512B`, `9.8K`, `102K`. */
export function shortRate(n: number): string {
  let value = n;
  for (const unit of ["B", "K", "M"]) {
    if (value < 999.5) return `${unit === "B" || value >= 9.95 ? Math.round(value) : value.toFixed(1)}${unit}`;
    value /= 1024;
  }
  return `${value.toFixed(1)}G`;
}

/** What a delay test gave: 0 is a node that did not answer. */
export const delayText = (ms: number) => (ms ? `${ms} ms` : t("format.timeout"));

const pad = (n: number) => String(n).padStart(2, "0");

export function date(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function dateTime(ms: number): string {
  const d = new Date(ms);
  return `${date(ms)} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** The same in short for today: `今天 19:18`. */
export function recent(ms: number): string {
  const time = dateTime(ms);
  return date(ms) === date(Date.now()) ? t("format.today", { time: time.slice(-5) }) : time;
}

/** A version as people write it; empty while it is not known. */
export const versionText = (version?: string | null) => (version ? `v${version}` : "");

/** How often, in few letters: `123 次`, `1.2 万次`, or `12.0K×` where people count by thousands. */
export const times = (n: number) =>
  n < 10_000
    ? t("format.times", { n })
    : t("format.manyTimes", { n: (n / (language() === "zh" ? 10_000 : 1000)).toFixed(1) });

/** A length of time: `5 秒`, `3 分钟`, `2 小时`. */
export function duration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return t("format.seconds", { n: seconds });
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? t("format.minutes", { n: minutes }) : t("format.hours", { n: Math.floor(minutes / 60) });
}
