import { createStore, useStore } from '@/store'

type Pending = { retry: () => void; drop?: () => void } | null

const asked = createStore<Pending>(null)

function end(): Pending {
  const pending = asked.get()
  asked.set(null)
  return pending
}

export function askConfirmation(retry: () => void, drop?: () => void): void {
  asked.set({ retry, drop })
}

export function finishConfirmation(): void {
  end()?.retry()
}

export function cancelConfirmation(): void {
  end()?.drop?.()
}

export function usePendingConfirmation(): boolean {
  return useStore(asked) !== null
}

export const CONFIRMATION_REQUIRED = 'confirmation_required'
