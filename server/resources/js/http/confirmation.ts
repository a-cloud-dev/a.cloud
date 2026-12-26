import { useSyncExternalStore } from 'react'

type Pending = { retry: () => void; drop?: () => void } | null

let pending: Pending = null
const listeners = new Set<() => void>()

function emit(): void {
  listeners.forEach((listener) => listener())
}

export function askConfirmation(retry: () => void, drop?: () => void): void {
  pending = { retry, drop }
  emit()
}

export function finishConfirmation(): void {
  const next = pending
  pending = null
  emit()
  next?.retry()
}

export function cancelConfirmation(): void {
  const next = pending
  pending = null
  emit()
  next?.drop?.()
}

export function usePendingConfirmation(): boolean {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => pending !== null,
    () => false,
  )
}

export const CONFIRMATION_REQUIRED = 'confirmation_required'
