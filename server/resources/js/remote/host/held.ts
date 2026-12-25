import type { Json } from '@a-cloud/ui/protocol'

export type Kind = 'choice' | 'typed' | 'committed'

type Sent<T> = { value: T; seq: number | null }

export type Held<T> = { sent: readonly Sent<T>[]; seen: T; isNewer: boolean; isOwn: boolean }

export type Now<T> = { value: T; ack: number; isBusy: boolean; isHere: boolean; isTyping: boolean }

const MOST_SENT = 64

const isBag = (value: Json): value is Record<string, Json> => typeof value === 'object' && value !== null && !Array.isArray(value)

export function same(one: Json, other: Json): boolean {
  if (one === other) return true
  if (Array.isArray(one)) return Array.isArray(other) && one.length === other.length && one.every((part, at) => same(part, other[at] ?? null))
  if (!isBag(one) || !isBag(other)) return false
  const keys = Object.keys(one)
  return keys.length === Object.keys(other).length && keys.every((key) => Object.hasOwn(other, key) && same(one[key] ?? null, other[key] ?? null))
}

export const nothingHeld = <T extends Json>(value: T): Held<T> => ({ sent: [], seen: value, isNewer: false, isOwn: false })

export const hold = <T extends Json>(held: Held<T>, value: T, seq: number | null): Held<T> => ({ ...held, sent: [...held.sent.slice(1 - MOST_SENT), { value, seq }] })

export const shownOf = <T extends Json>(held: Held<T>, value: T): T => {
  const last = held.sent.at(-1)
  return last ? last.value : value
}

function received<T extends Json>(held: Held<T>, { value, ack, isBusy }: Now<T>): Held<T> {
  if (same(held.seen, value)) return held
  const at = held.sent.findIndex((sent) => same(sent.value, value))
  if (at < 0) return { ...held, seen: value, isNewer: held.sent.length > 0 }
  const isOwn = held.isOwn || (!isBusy && held.sent[at]?.seq === ack)
  return { sent: held.sent.slice(at + 1), seen: value, isNewer: false, isOwn }
}

function isKept<T>({ sent, isNewer, isOwn }: Held<T>, { ack, isBusy, isHere, isTyping }: Now<T>, kind: Kind): boolean {
  const seq = sent.at(-1)?.seq
  if (seq === undefined) return false
  if (seq !== null && ack < seq) return true
  if (isOwn && kind !== 'committed') return false
  if (isBusy && seq !== null) return true
  if (kind === 'choice') return false
  return !isNewer || (kind === 'typed' && isHere && isTyping)
}

export function follow<T extends Json>(held: Held<T>, now: Now<T>, kind: Kind): Held<T> {
  const next = received(held, now)
  if (next.sent.length === 0 || isKept(next, now, kind)) return next
  return { ...next, sent: [], isNewer: false }
}
