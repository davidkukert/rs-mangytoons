/** Scrolls a horizontal strip (never the page) just enough to show `item`. */
export function revealInStrip(strip: HTMLElement | null | undefined, item: HTMLElement | null | undefined) {
  if (!strip || !item) return
  const s = strip.getBoundingClientRect()
  const i = item.getBoundingClientRect()
  if (i.left < s.left) strip.scrollLeft += i.left - s.left
  else if (i.right > s.right) strip.scrollLeft += i.right - s.right
}
