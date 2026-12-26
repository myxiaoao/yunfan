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

export const rate = (n: number) => (n ? `${bytes(n)}/s` : "–");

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

/** `1.2 万`, or `12.0K` where people count by thousands. */
const many = (n: number) => (language() === "zh" ? `${(n / 10_000).toFixed(1)} 万` : `${(n / 1000).toFixed(1)}K`);

/** A count in few letters: `123`, `1.2 万`. */
export const count = (n: number) => (n < 10_000 ? String(n) : many(n));

/** A length of time: `5 秒`, `3 分钟`, `2 小时`. */
export function duration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return t("format.seconds", { n: seconds });
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? t("format.minutes", { n: minutes }) : t("format.hours", { n: Math.floor(minutes / 60) });
}
