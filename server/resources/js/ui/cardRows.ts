import type { Row } from './boardMove'

export function cardRows(container: HTMLElement, without: string | null): Row[] {
  return [...container.querySelectorAll<HTMLElement>('li[data-index]')]
    .filter((row) => row.dataset.card !== without)
    .map((row) => {
      const box = row.getBoundingClientRect()
      return { index: Number(row.dataset.index), top: box.top, bottom: box.bottom }
    })
}
