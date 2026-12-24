import { beforeUnload, whenPageEnds } from '../../hooks/beforeUnload'

export type Leaver = { hurry: () => void; handOver: (epoch: unknown) => Uint8Array | null }

const unsent = new Set<Leaver>()
const gone = new Map<string, Leaver>()
let releases: readonly (() => void)[] = []

const sendAll = (): void => unsent.forEach((leaver) => leaver.hurry())

const askAndSend = (): boolean => {
  sendAll()
  return true
}

export const hasUnsentWords = (): boolean => unsent.size > 0

export function markUnsent(leaver: Leaver, isUnsent: boolean): void {
  const before = unsent.size
  if (isUnsent) unsent.add(leaver)
  else unsent.delete(leaver)
  if (before === 0 && unsent.size > 0) releases = [beforeUnload(askAndSend), whenPageEnds(sendAll)]
  if (before > 0 && unsent.size === 0) {
    releases.forEach((release) => release())
    releases = []
  }
}

export function holdPlace(place: string, leaver: Leaver): void {
  gone.set(place, leaver)
}

export function releasePlace(place: string, leaver: Leaver): void {
  if (gone.get(place) === leaver) gone.delete(place)
}

export const wordsLeftAt = (place: string, epoch: unknown): Uint8Array | null => gone.get(place)?.handOver(epoch) ?? null
