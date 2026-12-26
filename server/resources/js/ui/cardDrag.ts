import { useState, type DragEvent } from 'react'

export function useCardDrag<T>() {
  const [dragged, setDragged] = useState<T | null>(null)
  return {
    dragged,
    start: (item: T) => (event: DragEvent) => {
      event.dataTransfer.effectAllowed = 'move'
      event.dataTransfer.setData('text/plain', '')
      setDragged(item)
    },
    end: () => setDragged(null),
  }
}

export function slotIndex(event: DragEvent, container: HTMLElement, selector: string): number {
  const cards = [...container.querySelectorAll<HTMLElement>(selector)]
  const index = cards.findIndex((card) => {
    const box = card.getBoundingClientRect()
    return event.clientY < box.top + box.height / 2
  })
  return index === -1 ? cards.length : index
}
