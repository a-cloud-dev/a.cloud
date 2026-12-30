import { useEffectEvent, useLayoutEffect, useState, type RefObject } from 'react'
import { flushSync } from 'react-dom'
import { scrollerOf } from '../dom/showPlace'

export type Sight = { from: number; to: number; step: number }

const ROW_STEP = 29
const GAP = 1
const DRAWN_WHOLE = 100
const FIRST_ROWS = 40
const BEYOND = 12
const NEAR = 4

function lookAt(tree: HTMLElement, scroller: HTMLElement | null, before: Sight): Sight {
  const row = tree.querySelector<HTMLElement>('[role=treeitem]')?.offsetHeight
  const step = row ? row + GAP : before.step
  const { top } = tree.getBoundingClientRect()
  const room = scroller?.getBoundingClientRect()
  const first = Math.floor((Math.max(0, room?.top ?? 0) - top) / step)
  const last = Math.ceil((Math.min(innerHeight, room?.bottom ?? innerHeight) - top) / step)
  const isCovered = step === before.step && first - NEAR >= before.from && last + NEAR <= before.to && before.to - before.from <= last - first + 3 * BEYOND
  return isCovered ? before : { from: first - BEYOND, to: last + BEYOND, step }
}

export function useRowsInSight(tree: RefObject<HTMLElement | null>, count: number): Sight {
  const [sight, setSight] = useState<Sight>({ from: 0, to: FIRST_ROWS, step: ROW_STEP })
  const isWhole = count <= DRAWN_WHOLE
  const look = useEffectEvent((scroller: HTMLElement | null) => {
    const element = tree.current
    if (element) setSight((before) => lookAt(element, scroller, before))
  })
  useLayoutEffect(() => {
    const element = tree.current
    if (isWhole || !element) return
    const scroller = scrollerOf(element)
    const again = () => look(scroller)
    const atOnce = () => flushSync(again)
    again()
    const sizes = new ResizeObserver(again)
    sizes.observe(element)
    if (scroller) sizes.observe(scroller)
    document.addEventListener('scroll', atOnce, { capture: true, passive: true })
    addEventListener('resize', again)
    return () => {
      sizes.disconnect()
      document.removeEventListener('scroll', atOnce, { capture: true })
      removeEventListener('resize', again)
    }
  }, [tree, count, isWhole])
  return isWhole ? { from: 0, to: count, step: sight.step } : sight
}
