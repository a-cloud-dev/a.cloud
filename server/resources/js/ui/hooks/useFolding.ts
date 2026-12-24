import { useLayoutEffect, useState, type RefObject } from 'react'
import { useElementSize } from './useElementSize'

const TITLE_MIN = 96
const ROUNDING = 1

const crowded = (row: HTMLElement) => {
  const title = row.querySelector<HTMLElement>('[data-slot="header-title"]')
  const crushed = title !== null && title.scrollWidth - title.clientWidth > ROUNDING && title.clientWidth < TITLE_MIN
  return crushed || row.scrollWidth > row.clientWidth
}

export function useFolding(ref: RefObject<HTMLElement | null>, most: number, content: string): number {
  const { width } = useElementSize(ref)
  const at = `${width}|${content}`
  const [fit, setFit] = useState({ at, folded: 0 })
  const folded = fit.at === at ? fit.folded : 0
  useLayoutEffect(() => {
    const row = ref.current
    if (row && folded <= most && crowded(row)) setFit({ at, folded: folded + 1 })
  }, [ref, at, folded, most])
  return folded
}
