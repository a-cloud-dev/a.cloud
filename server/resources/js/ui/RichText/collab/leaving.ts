import { later } from '../../timers'
import { beforeUnload, whenPageEnds } from '../../dom/beforeUnload'
import { keepWords, takeWords, type Words } from './keptWords'

export type Leaver = { hurry: () => void; handOver: (epoch: unknown) => Uint8Array | null; unsent: () => Words | null }

const unsent = new Set<Leaver>()
let gone: readonly { place: string; leaver: Leaver }[] = []
const LONGEST_WAIT_MS = 10_000

let waiting: readonly (() => void)[] = []
let releases: readonly (() => void)[] = []

const sendAll = (): void => unsent.forEach((leaver) => leaver.hurry())

const sendAndKeepAll = (): void => {
  sendAll()
  keepWords([...unsent].flatMap((leaver) => leaver.unsent() ?? []))
}

const askAndSend = (): boolean => {
  sendAll()
  return true
}

export const hasUnsentWords = (): boolean => unsent.size > 0

export function markUnsent(leaver: Leaver, isUnsent: boolean): void {
  const before = unsent.size
  if (isUnsent) unsent.add(leaver)
  else unsent.delete(leaver)
  if (before === 0 && unsent.size > 0) releases = [beforeUnload(askAndSend), whenPageEnds(sendAndKeepAll)]
  if (before > 0 && unsent.size === 0) {
    releases.forEach((release) => release())
    releases = []
  }
}

export function holdPlace(place: string, leaver: Leaver): void {
  gone = [...gone, { place, leaver }]
}

export function releasePlace(place: string, leaver: Leaver): void {
  gone = gone.filter((one) => one.place !== place || one.leaver !== leaver)
  waiting.forEach((look) => look())
}

export function whenWordsAreIn(app: string): Promise<void> {
  const isIn = () => !gone.some(({ place }) => place.startsWith(`${app}/`))
  if (isIn()) return Promise.resolve()
  return new Promise((resolve) => {
    const done = () => {
      waiting = waiting.filter((other) => other !== look)
      cancel()
      resolve()
    }
    const look = () => {
      if (isIn()) done()
    }
    const cancel = later(done, LONGEST_WAIT_MS)
    waiting = [...waiting, look]
  })
}

export const wordsLeftAt = (place: string, epoch: unknown): Uint8Array[] => [
  ...gone.flatMap((one) => (one.place === place ? (one.leaver.handOver(epoch) ?? []) : [])),
  ...takeWords(place, epoch),
]
