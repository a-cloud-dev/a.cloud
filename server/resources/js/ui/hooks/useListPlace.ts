import { useLayoutEffect, useState, type RefObject } from 'react'

export function useListPlace(list: RefObject<HTMLElement | null>, onWidth: (width: number) => void): number {
  const [top, setTop] = useState(0)
  useLayoutEffect(() => {
    const element = list.current
    if (!element) return
    const measure = () => {
      setTop(element.offsetTop)
      onWidth(element.clientWidth)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [list, onWidth])
  return top
}
