import { useLayoutEffect, useState, type RefObject } from 'react'
import { useElementSize } from './useElementSize'

const REMEMBERED = 12

export const overflows = (element: HTMLElement) => element.scrollWidth > element.clientWidth

export function useShrinkToFit(ref: RefObject<HTMLElement | null>, most: number, content: string, isCrowded = overflows): number {
  const { width } = useElementSize(ref)
  const at = `${Math.floor(width)}|${content}`
  const [fits, setFits] = useState<ReadonlyMap<string, number>>(new Map())
  const taken = fits.get(at) ?? 0
  useLayoutEffect(() => {
    const element = ref.current
    if (element && taken < most && isCrowded(element)) setFits((known) => new Map([...known].slice(-REMEMBERED)).set(at, taken + 1))
  }, [ref, at, taken, most, isCrowded])
  return taken
}
