import { useEffect, useRef, useSyncExternalStore } from 'react'
import type { LucideIcon } from '../Icon'

export type AppPrimary = { label: string; icon: LucideIcon; disabled?: boolean; run: () => void }

type Bar = { primary: AppPrimary | null; settings: (() => void) | null; filled: boolean }

const EMPTY: Bar = { primary: null, settings: null, filled: false }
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

export function useAppBar(): Bar {
  return useSyncExternalStore(
    subscribe,
    () => bar,
    () => EMPTY,
  )
}
