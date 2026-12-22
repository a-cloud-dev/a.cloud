import { useEffect, useEffectEvent, type RefObject } from 'react'
import type { Row } from '../boardMove'

export function cardRows(container: HTMLElement, without: string | null): Row[] {
  return [...container.querySelectorAll<HTMLElement>('li[data-index]')]
    .filter((row) => row.dataset.card !== without)
    .map((row) => {
      const box = row.getBoundingClientRect()
      return { index: Number(row.dataset.index), top: box.top, bottom: box.bottom }
    })
}

export function useBoardFocus(container: RefObject<HTMLElement | null>, card: string | null, done: () => void): void {
  useEffect(() => {
    if (card === null) return
    const button = container.current?.querySelector<HTMLButtonElement>(`li[data-card="${CSS.escape(card)}"] button`)
    if (!button) return
    button.focus()
    done()
  })
}

export function useBoardReveal(index: number | null, show: (index: number) => void): void {
  const reveal = useEffectEvent(show)
  useEffect(() => {
    if (index !== null) reveal(index)
  }, [index])
}
