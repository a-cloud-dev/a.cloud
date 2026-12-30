import type { BegunMessage } from '@a-cloud/ui/begin'
import { giveToTab, takeFromOpener } from '@/ui/dom/handover'

export type Giver = { app: string | null; name: string; address: string; logo?: string | null; icon: string }
export type Carried = { app: string; message: BegunMessage | null; nodes: Record<string, number>; from: Giver; isTab: boolean; isLink?: true }

const WAITS_MS = 30_000

let waiting: Carried | null = null
let awaited = ''
let since = 0
let arriving: Promise<void> | null = null

export function carry(next: Carried | null, address: string): void {
  waiting = next
  awaited = address
  since = performance.now()
}

export const isAwaited = (address: string): boolean => waiting !== null && address === awaited

export const awaitsForm = (address: string): boolean => isAwaited(address) && waiting?.isLink !== true

export function passed(address: string, app: string | null): void {
  if (!waiting || address === awaited) return
  waiting = waiting.app === app ? { ...waiting, message: null, nodes: {} } : null
}

export function take(app: string): Carried | null {
  const found = waiting
  waiting = null
  return found?.app === app && performance.now() - since < WAITS_MS ? found : null
}

export const arrival = (): Promise<void> | null => arriving

export const openTab = (address: string, prepared: Promise<Carried | null>): boolean => giveToTab(address, prepared.then((carried) => carried && { ...carried, isTab: true }))

export function awaitArrival(address: string): void {
  const coming = takeFromOpener<Carried>()
  if (!coming) return
  arriving = coming.then((carried) => {
    arriving = null
    carry(carried, address)
  })
}
