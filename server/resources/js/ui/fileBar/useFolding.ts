import { useLayoutEffect, useState, type RefObject } from 'react'
import { useElementSize } from '../hooks/useElementSize'

const TITLE_MIN = 96
const ROUNDING = 1
const REMEMBERED = 12

const crowded = (row: HTMLElement) => {
  const title = row.querySelector<HTMLElement>('[data-slot="header-title"]')
  const crushed = title !== null && title.scrollWidth - title.clientWidth > ROUNDING && title.clientWidth < TITLE_MIN
  return crushed || row.scrollWidth > row.clientWidth
}

export function useFolding(ref: RefObject<HTMLElement | null>, most: number, content: string): number {
  const { width } = useElementSize(ref)
  const at = `${width}|${content}`
  const [fits, setFits] = useState<ReadonlyMap<string, number>>(new Map())
  const folded = fits.get(at) ?? 0
  useLayoutEffect(() => {
    const row = ref.current
    if (row && folded <= most && crowded(row)) setFits((known) => new Map([...known].slice(-REMEMBERED)).set(at, folded + 1))
  }, [ref, at, folded, most])
  return folded
}
