// How light fades. Two stops alone leave an edge that shows, so it goes slower towards its end.
const LEFT = [100, 74, 46, 22, 7, 0];

/** The stops of a gradient, for a class, from `share` percent of a color of the theme to none of it. */
export const fading = (color: string, share: number) =>
  LEFT.map((left, i) => {
    const alpha = Math.round((left * share) / 100);
    return `color-mix(in_oklab,var(--${color})_${alpha}%,transparent)_${i * 20}%`;
  }).join(",");
