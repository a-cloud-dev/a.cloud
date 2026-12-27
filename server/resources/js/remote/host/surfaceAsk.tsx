import { useEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import { isInFront } from '@/ui/dom/frameReach'
import { frame as nextFrame } from '@/ui/timers'
import { Menu } from '@/ui/Menu'
import { readyView } from '@/ui/readyView'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import type { DialogAsked, MenuAsked } from '../surface/protocol.ts'
import { menuEntries } from './actions.tsx'
import { fieldsTwice } from './askedTabs.ts'

export type Ask = (asked: MenuAsked | DialogAsked, reach: { clickArrived: () => Promise<void> }) => Promise<unknown>

const Dialog = readyView(() => import('./surfaceDialog.tsx').then((module) => module.SurfaceDialog))

type Box = { left: number; top: number; width: number; height: number; ceiling: number }
type Shown = { turn: number; asked: DialogAsked } | { turn: number; asked: MenuAsked; box: Box }

const isIcon = (name: string | undefined): name is keyof typeof PLUGIN_ICON_GLYPHS => name !== undefined && Object.hasOwn(PLUGIN_ICON_GLYPHS, name)

const within = (value: number, from: number, to: number) => Math.min(Math.max(value, from), to)

function boxOf(frame: Element, { x, y, width, height }: MenuAsked['anchor']): Box {
  const around = frame.getBoundingClientRect()
  const right = Math.min(around.right, window.innerWidth)
  const bottom = Math.min(around.bottom, window.innerHeight)
  const left = within(around.left + x, around.left, right)
  const top = within(around.top + y, around.top, bottom)
  return { left, top, width: within(width, 0, right - left), height: within(height, 0, bottom - top), ceiling: Math.max(0, around.top) }
}

function useCloseOnMoving(open: boolean, close: () => void) {
  const closing = useRef(close)
  useEffect(() => void (closing.current = close))
  useEffect(() => {
    if (!open) return
    const moved = (event: Event) => {
      if (!(event.target instanceof Element && event.target.closest('[data-slot="menu"]'))) closing.current()
    }
    window.addEventListener('scroll', moved, true)
    window.addEventListener('resize', moved)
    return () => {
      window.removeEventListener('scroll', moved, true)
      window.removeEventListener('resize', moved)
    }
  }, [open])
}

const FIRST_ITEM = '[data-slot="menu"] [role^="menuitem"]:not([data-disabled])'

function useStartAtFirst(wanted: boolean) {
  useEffect(() => (wanted ? nextFrame(() => document.querySelector<HTMLElement>(FIRST_ITEM)?.focus()) : undefined), [wanted])
}

type AnchoredProps = { asked: MenuAsked; box: Box; answer: (value: string | null) => void }

function AnchoredMenu({ asked, box: { ceiling, ...place }, answer }: AnchoredProps) {
  useStartAtFirst(asked.keyboard)
  const items = asked.entries.map((entry) => ({ ...entry, icon: isIcon(entry.icon) ? entry.icon : undefined }))
  return createPortal(
    <Menu
      open
      label={asked.label}
      restoreFocus={false}
      keepBelow={ceiling}
      onOpenChange={(open) => (open ? undefined : answer(null))}
      trigger={<span aria-hidden className="pointer-events-none fixed" style={place} />}
      entries={menuEntries({ items }, (item) => answer(item.id))}
    />,
    document.body,
  )
}

export function useSurfaceAsking(frame: RefObject<HTMLIFrameElement | null>, app: string): { ask: Ask; shown: ReactNode } {
  const [shown, setShown] = useState<Shown | null>(null)
  const pending = useRef<((value: unknown) => void) | null>(null)
  const turn = useRef(0)

  const take = () => {
    const resolve = pending.current
    pending.current = null
    setShown(null)
    return resolve
  }
  const chosen = (value: unknown) => {
    const resolve = take()
    if (!resolve) return
    nextFrame(() => {
      frame.current?.focus()
      resolve(value)
    })
  }

  const ask: Ask = async (asked, reach) => {
    const element = frame.current
    if (!element || !isInFront(element)) return null
    const twice = asked.t === 'dialog' ? fieldsTwice(asked) : []
    if (twice.length > 0) throw new Error(`more than one field of this dialog is called ${twice.join(', ')}`)
    if (!pending.current) await reach.clickArrived()
    if (asked.t === 'dialog') await Dialog.prepare()
    take()?.(null)
    turn.current += 1
    const next: Shown = asked.t === 'menu' ? { turn: turn.current, asked, box: boxOf(element, asked.anchor) } : { turn: turn.current, asked }
    return new Promise((resolve) => {
      pending.current = resolve
      setShown(next)
    })
  }

  useCloseOnMoving(shown?.asked.t === 'menu', () => chosen(null))
  useEffect(() => () => void (pending.current = null), [])

  if (!shown) return { ask, shown: null }
  const drawn = 'box' in shown ? <AnchoredMenu key={shown.turn} asked={shown.asked} box={shown.box} answer={chosen} /> : <Dialog.View key={shown.turn} asked={shown.asked} app={app} answer={chosen} />
  return { ask, shown: drawn }
}
