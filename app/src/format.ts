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

/** What a delay test gave: 0 is a node that did not answer. */
export const delayText = (ms: number) => (ms ? `${ms} ms` : "超时");

const pad = (n: number) => String(n).padStart(2, "0");

export function date(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function dateTime(ms: number): string {
  const d = new Date(ms);
  return `${date(ms)} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** A count in few letters: `123`, `1.2 万`. */
export const count = (n: number) => (n < 10_000 ? String(n) : `${(n / 10_000).toFixed(1)} 万`);

/** A length of time: `5 秒`, `3 分钟`, `2 小时`. */
export function duration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return `${seconds} 秒`;
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? `${minutes} 分钟` : `${Math.floor(minutes / 60)} 小时`;
}
