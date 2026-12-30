import { useEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import { useT } from '@/i18n'
import { isInFront } from '@/ui/dom/frameReach'
import { giveFocus } from '@/ui/dom/returnFocus'
import { frame as nextFrame } from '@/ui/timers'
import { EmojiPicker, prepareEmoji } from '@/ui/EmojiPicker'
import { Menu } from '@/ui/Menu'
import { readyView } from '@/ui/readyView'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import type { Copied } from './useCopy.ts'
import type { DialogAsked, EmojiAsked, MenuAsked } from '../surface/protocol.ts'
import { menuEntries, type MenuItem } from './actions.tsx'
import { beginMenu } from './begin.tsx'
import type { Beginning } from './useBegin.ts'
import { fieldsTwice } from './askedTabs.ts'
import { fieldsAstray } from './askedWhen.ts'
import { useGrant } from './surfaceGrant.ts'
import { UNASKED } from './surfaceReach.ts'

export type Ask = (asked: MenuAsked | EmojiAsked | DialogAsked, reach: { clickArrived: () => Promise<boolean> }) => Promise<unknown>

const Dialog = readyView(() => import('./surfaceDialog.tsx').then((module) => module.SurfaceDialog))

type Box = { left: number; top: number; width: number; height: number; ceiling: number }
type Shown = { turn: number; asked: DialogAsked } | { turn: number; asked: MenuAsked | EmojiAsked; box: Box }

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

function useCloseOnFrame(open: boolean, frame: RefObject<HTMLIFrameElement | null>, close: () => void) {
  const closing = useRef(close)
  useEffect(() => void (closing.current = close))
  useEffect(() => {
    if (!open) return
    let stop: (() => void) | undefined
    const left = () => {
      stop?.()
      stop = nextFrame(() => {
        if (frame.current && document.activeElement === frame.current) closing.current()
      })
    }
    window.addEventListener('blur', left)
    return () => {
      stop?.()
      window.removeEventListener('blur', left)
    }
  }, [open, frame])
}

const FIRST_ITEM = '[data-slot="menu"] [role^="menuitem"]:not([data-disabled])'

function useStartAtFirst(wanted: boolean) {
  useEffect(() => (wanted ? nextFrame(() => document.querySelector<HTMLElement>(FIRST_ITEM)?.focus()) : undefined), [wanted])
}

type AskedEntry = MenuAsked['entries'][number]
type AskedBegin = Extract<AskedEntry, { begin: unknown }>

const isAskedBegin = (entry: AskedEntry): entry is AskedBegin => 'begin' in entry

const itemsOf = ({ entries }: MenuAsked) => entries.map((entry) => (isAskedBegin(entry) ? entry : { ...entry, icon: isIcon(entry.icon) ? entry.icon : undefined }))

type Copy = (given: Copied) => Promise<void>
type Means = { copy: Copy; link: (to: string | undefined) => string | null; beginning: Beginning }
type AnchoredProps<Asked> = { asked: Asked; box: Box; answer: (value: string | null) => void }

const placed = (style: Omit<Box, 'ceiling'>) => <span aria-hidden className="pointer-events-none fixed" style={style} />

function AnchoredMenu({ asked, box: { ceiling, ...place }, means, answer }: AnchoredProps<MenuAsked> & { means: Means }) {
  useStartAtFirst(asked.keyboard)
  const t = useT()
  const items = itemsOf(asked)
  const begun = (item: AskedBegin) => beginMenu(means.beginning.entries(item.id, item.begin).map((entry) => ({ ...entry, run: () => (answer(null), entry.run()) })))
  const choose = (item: MenuItem) => {
    if (item.copy !== undefined) void means.copy(item.copy)
    answer(item.to === undefined ? item.id : null)
  }
  const entries = menuEntries({ items }, choose, { link: means.link, begun })
  return createPortal(
    <Menu
      open
      label={asked.label}
      restoreFocus={false}
      keepBelow={ceiling}
      onOpenChange={(open) => (open ? undefined : answer(null))}
      trigger={placed(place)}
      entries={entries.length > 0 ? entries : [{ id: 'begin:none', label: t('begin.none'), disabled: true, onSelect: () => undefined }]}
    />,
    document.body,
  )
}

function AnchoredEmoji({ box: { left, top, width, height }, answer }: Omit<AnchoredProps<EmojiAsked>, 'asked'>) {
  return createPortal(<EmojiPicker open restoreFocus={false} trigger={placed({ left, top, width, height })} onOpenChange={(open) => (open ? undefined : answer(null))} onChoose={answer} />, document.body)
}

export function useSurfaceAsking(frame: RefObject<HTMLIFrameElement | null>, app: string, means: Means): { ask: Ask; allow: () => void; shown: ReactNode } {
  const [shown, setShown] = useState<Shown | null>(null)
  const pending = useRef<((value: unknown) => void) | null>(null)
  const turn = useRef(0)
  const grant = useGrant()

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
      if (frame.current) giveFocus(frame.current)
      if (value !== null) grant.give()
      resolve(value)
    })
  }

  const isClicked = (reach: Parameters<Ask>[1]) => (pending.current ? navigator.userActivation?.isActive === true : reach.clickArrived())

  const ask: Ask = async (asked, reach) => {
    const isGranted = grant.take()
    const element = frame.current
    if (!element || !isInFront(element)) return null
    const twice = asked.t === 'dialog' ? fieldsTwice(asked) : []
    if (twice.length > 0) throw new Error(`more than one field of this dialog is called ${twice.join(', ')}`)
    const astray = asked.t === 'dialog' ? fieldsAstray(asked) : []
    if (astray.length > 0) throw new Error(`no field of this dialog decides when ${astray.join(', ')} is shown`)
    const outward = asked.t === 'menu' ? asked.entries.find((entry) => !isAskedBegin(entry) && entry.to !== undefined && means.link(entry.to) === null) : undefined
    if (outward) throw new Error(`the address of ${outward.id} leaves the plugin`)
    if (!isGranted && !(asked.clicked && (await isClicked(reach)))) throw new Error(UNASKED)
    if (asked.t === 'dialog') await Dialog.prepare()
    if (asked.t === 'emoji') await prepareEmoji()
    take()?.(null)
    turn.current += 1
    const next: Shown = asked.t === 'dialog' ? { turn: turn.current, asked } : { turn: turn.current, asked, box: boxOf(element, asked.anchor) }
    return new Promise((resolve) => {
      pending.current = resolve
      setShown(next)
    })
  }

  useCloseOnMoving(shown?.asked.t === 'menu', () => chosen(null))
  useCloseOnFrame(shown?.asked.t === 'emoji', frame, () => chosen(null))
  useEffect(() => () => void (pending.current = null), [])

  const asking = { ask, allow: grant.give, shown: null }
  if (!shown) return asking
  const { turn: key, asked } = shown
  if (asked.t === 'dialog') return { ...asking, shown: <Dialog.View key={key} asked={asked} app={app} answer={chosen} /> }
  if (!('box' in shown)) return asking
  return { ...asking, shown: asked.t === 'emoji' ? <AnchoredEmoji key={key} box={shown.box} answer={chosen} /> : <AnchoredMenu key={key} means={means} asked={asked} box={shown.box} answer={chosen} /> }
}
