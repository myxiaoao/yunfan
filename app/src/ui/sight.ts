// Whether a part of a page can still be seen, so that what moves by itself rests while the page has scrolled past it.
import { context, effect, signal, type ViewRef } from "nsh";

/** The page around: what it scrolls in, and a number that is another one after each scroll. */
export const PageAround = context<{ view: () => ViewRef | undefined; scrolls: () => number } | null>(null);

/** Whether the page has not scrolled past `view`. Below its end counts as in sight: what comes and goes above can
 * bring that up without a scroll, and it would stand still before the user's eyes. */
export function inSight(view: () => ViewRef | undefined): () => boolean {
  const page = PageAround();
  const isSeen = signal(true);
  const look = async () => {
    const [own, around] = await Promise.all([view()?.measure(), page?.view()?.measure()]);
    if (own && around) isSeen.set(own.pagePosition.y + own.bounds.size.height > around.pagePosition.y);
  };
  effect(() => {
    if (page?.scrolls()) void look();
  });
  return isSeen;
}
