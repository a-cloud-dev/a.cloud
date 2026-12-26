import { useLayoutEffect, useState, type RefObject } from 'react'

export function useRoomBeside(anchor: RefObject<HTMLElement | null>): number | null | undefined {
  const [room, setRoom] = useState<number | null>()
  useLayoutEffect(() => {
    const row = anchor.current?.parentElement
    if (!row) return
    const columns = () => [...row.children].filter((child): child is HTMLElement => child instanceof HTMLElement && child.hasAttribute('data-beside'))
    const measure = () => setRoom(row.clientWidth === 0 ? null : row.clientWidth - columns().reduce((taken, column) => taken + column.offsetWidth, 0))
    measure()
    const observer = new ResizeObserver(measure)
    ;[row, ...columns()].forEach((element) => observer.observe(element))
    return () => observer.disconnect()
  }, [anchor])
  return room
}
