import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react'
import type { IconName } from '@a-cloud/ui/marks'
import type { OpenFile, OpenPage } from './fileBar/state'
import type { LucideIcon } from './Icon'
import type { MenuEntry } from './Menu'
import { createStore, useStore } from '@/store'

export type AppPrimary = { label: string; icon: LucideIcon; disabled?: boolean; run?: () => void; entries?: readonly MenuEntry[] }

export type NavMode = 'side' | 'strip' | 'none' | 'bare'
export type NavTab = { href?: string; press?: number; pressed?: boolean; label: string; icon: IconName; colour?: string; active: boolean; count?: number; strong?: boolean }
export type NavTold = { mode: NavMode; tabs: NavTab[] }
type ShownNav = NavTold & { press: (id: number) => void }

type Bar = { primary: AppPrimary | null; settings: (() => void) | null; filled: boolean; nav: ShownNav | null; strip: boolean; covered: boolean; file: OpenFile | null; page: OpenPage | null; passed: string | null; search: (() => boolean) | null; searching: boolean }

const EMPTY: Bar = { primary: null, settings: null, filled: false, nav: null, strip: false, covered: false, file: null, page: null, passed: null, search: null, searching: false }
const bar = createStore(EMPTY)

const publish = (change: Partial<Bar>): void => bar.set({ ...bar.get(), ...change })

export function useAppPrimary(primary: AppPrimary | null, told = ''): void {
  const heldRef = useRef(primary)
  useEffect(() => {
    heldRef.current = primary
  })
  const label = primary?.label ?? null
  const icon = primary?.icon ?? null
  const disabled = primary?.disabled ?? false
  useEffect(() => {
    if (label === null || icon === null) {
      publish({ primary: null })
      return
    }
    publish({ primary: { label, icon, disabled, entries: heldRef.current?.entries, run: () => heldRef.current?.run?.() } })
    return () => publish({ primary: null })
  }, [label, icon, disabled, told])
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

export function useBarPart<K extends 'filled' | 'strip' | 'covered' | 'file' | 'passed'>(part: K, value: Bar[K]): void {
  useLayoutEffect(() => {
    if (value === EMPTY[part]) return
    publish({ [part]: value })
    return () => publish({ [part]: EMPTY[part] })
  }, [part, value])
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

export const leadToSearch = (): boolean => bar.get().search?.() ?? false

export const endSearching = (): void => publish({ searching: false })

export const useAppBar = (): Bar => useStore(bar)
