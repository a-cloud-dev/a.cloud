export type Box = { left: number; top: number; right: number; bottom: number }

export function gridColumns(container: HTMLElement | null): number {
  const grid = container?.querySelector<HTMLElement>('[role=presentation]')
  if (!grid) return 1
  return Math.max(1, getComputedStyle(grid).gridTemplateColumns.split(' ').length)
}

export function entryIdsInBox(container: HTMLElement, box: Box): number[] {
  const origin = container.getBoundingClientRect()
  const found: number[] = []
  for (const element of container.querySelectorAll<HTMLElement>('[data-entry]')) {
    const rect = element.getBoundingClientRect()
    const left = rect.left - origin.left + container.scrollLeft
    const top = rect.top - origin.top + container.scrollTop
    const overlaps = box.left < left + rect.width && box.right > left && box.top < top + rect.height && box.bottom > top
    if (overlaps) found.push(Number(element.dataset.entry))
  }
  return found
}
