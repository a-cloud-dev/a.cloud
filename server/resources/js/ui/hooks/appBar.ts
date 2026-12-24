import { useEffect, useLayoutEffect, useRef, useSyncExternalStore } from 'react'
import type { IconName } from '@a-cloud/ui/marks'
import type { OpenFile } from '../fileBar/state'
import type { LucideIcon } from '../Icon'

export type AppPrimary = { label: string; icon: LucideIcon; disabled?: boolean; run: () => void }

export type NavMode = 'side' | 'strip' | 'none' | 'bare'
export type NavTab = { href: string; label: string; icon: IconName; colour?: string; active: boolean; count?: number; strong?: boolean }
export type NavTold = { mode: NavMode; tabs: NavTab[] }

type Bar = { primary: AppPrimary | null; settings: (() => void) | null; filled: boolean; nav: NavTold | null; strip: boolean; file: OpenFile | null }

const EMPTY: Bar = { primary: null, settings: null, filled: false, nav: null, strip: false, file: null }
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

export function useAppNav(told: string): void {
  useEffect(() => {
    const nav: NavTold = JSON.parse(told)
    publish({ nav })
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

export function useAppBar(): Bar {
  return useSyncExternalStore(
    subscribe,
    () => bar,
    () => EMPTY,
  )
}
