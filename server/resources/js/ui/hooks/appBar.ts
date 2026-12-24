import { useEffect, useLayoutEffect, useRef, useSyncExternalStore, type RefObject } from 'react'
import type { IconName } from '@a-cloud/ui/marks'
import type { OpenFile, OpenPage } from '../fileBar/state'
import type { LucideIcon } from '../Icon'

export type AppPrimary = { label: string; icon: LucideIcon; disabled?: boolean; run: () => void }

export type NavMode = 'side' | 'strip' | 'none' | 'bare'
export type NavTab = { href?: string; press?: number; pressed?: boolean; label: string; icon: IconName; colour?: string; active: boolean; count?: number; strong?: boolean }
export type NavTold = { mode: NavMode; tabs: NavTab[] }
type ShownNav = NavTold & { press: (id: number) => void }

type Bar = { primary: AppPrimary | null; settings: (() => void) | null; filled: boolean; nav: ShownNav | null; strip: boolean; file: OpenFile | null; page: OpenPage | null; passed: string | null; search: (() => boolean) | null; searching: boolean }

const EMPTY: Bar = { primary: null, settings: null, filled: false, nav: null, strip: false, file: null, page: null, passed: null, search: null, searching: false }
let bar: Bar = EMPTY
const listeners = new Set<() => void>()

function publish(change: Partial<Bar>): void {
  bar = { ...bar, ...change }
  listeners.forEach((listener) => listener())
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useAppPrimary(primary: AppPrimary | null): void {
  const runRef = useRef(primary?.run)
  useEffect(() => {
    runRef.current = primary?.run
  })
  const label = primary?.label ?? null
  const icon = primary?.icon ?? null
  const disabled = primary?.disabled ?? false
  useEffect(() => {
    if (label === null || icon === null) {
      publish({ primary: null })
      return
    }
    publish({ primary: { label, icon, disabled, run: () => runRef.current?.() } })
    return () => publish({ primary: null })
  }, [label, icon, disabled])
}

export function useAppSettings(settings: (() => void) | null): void {
  const ref = useRef(settings)
  useEffect(() => {
    ref.current = settings
  })
  const active = settings !== null
  useEffect(() => {
    if (!active) {
      publish({ settings: null })
      return
    }
    publish({ settings: () => ref.current?.() })
    return () => publish({ settings: null })
  }, [active])
}

export function useAppFilled(filled: boolean): void {
  useEffect(() => {
    if (!filled) return
    publish({ filled: true })
    return () => publish({ filled: false })
  }, [filled])
}

export function useAppNav(told: string, press: (id: number) => void): void {
  const pressRef = useRef(press)
  useEffect(() => {
    pressRef.current = press
  })
  useEffect(() => {
    const nav: NavTold = JSON.parse(told)
    publish({ nav: { ...nav, press: (id) => pressRef.current(id) } })
    return () => publish({ nav: null })
  }, [told])
}

export function useStripShown(strip: boolean): void {
  useEffect(() => {
    if (!strip) return
    publish({ strip: true })
    return () => publish({ strip: false })
  }, [strip])
}

export function useAppFile(file: OpenFile): void {
  useLayoutEffect(() => {
    publish({ file })
    return () => publish({ file: null })
  }, [file])
}

export function useAppPage(page: OpenPage | null): void {
  const heldRef = useRef(page)
  useLayoutEffect(() => {
    heldRef.current = page
  })
  const { state, title, colour, back, start, end } = page ?? {}
  const told = JSON.stringify(page && { title, colour, back: back?.label, start, end })
  useLayoutEffect(() => {
    if (!state) return
    const { back: way, start: first, end: actions = [], title: name, colour: tint } = heldRef.current ?? {}
    publish({ page: { state, title: name, colour: tint, start: first, end: actions, back: way && { label: way.label, go: () => heldRef.current?.back?.go() }, press: (id) => heldRef.current?.press(id) } })
    return () => publish({ page: null })
  }, [state, told])
}

export function useAppPassed(title: string | null): void {
  useLayoutEffect(() => {
    if (title === null) return
    publish({ passed: title })
    return () => publish({ passed: null })
  }, [title])
}

function leadInto(input: HTMLInputElement | null): boolean {
  if (input === null || input === document.activeElement) return false
  if (input.checkVisibility()) input.focus()
  else publish({ searching: true })
  return true
}

export function useAppSearch(input: RefObject<HTMLInputElement | null>): void {
  useEffect(() => {
    publish({ search: () => leadInto(input.current) })
    return () => publish({ search: null, searching: false })
  }, [input])
}

export const leadToSearch = (): boolean => bar.search?.() ?? false

export const endSearching = (): void => publish({ searching: false })

export function useAppBar(): Bar {
  return useSyncExternalStore(
    subscribe,
    () => bar,
    () => EMPTY,
  )
}
