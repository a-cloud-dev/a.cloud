import { fromText, toText } from './wire'

export type Words = { place: string; epoch: unknown; update: Uint8Array }
type Kept = { place: string; epoch: unknown; update: string; until: number }

const KEY = 'acloud.words'
const LONGEST_MS = 5 * 60_000

function read(): Kept[] {
  try {
    const kept: Kept[] | null = JSON.parse(sessionStorage.getItem(KEY) ?? 'null')
    return (kept ?? []).filter(({ until }) => until > Date.now())
  } catch (cause) {
    console.warn(`kept words are unreadable: ${String(cause)}`)
    return []
  }
}

function write(kept: readonly Kept[]): void {
  try {
    if (kept.length === 0) sessionStorage.removeItem(KEY)
    else sessionStorage.setItem(KEY, JSON.stringify(kept))
  } catch (cause) {
    console.warn(`words are not kept: ${String(cause)}`)
  }
}

export function keepWords(words: readonly Words[]): void {
  if (words.length === 0) return
  const until = Date.now() + LONGEST_MS
  write([...read(), ...words.map(({ place, epoch, update }) => ({ place, epoch, update: toText(update), until }))])
}

export function takeWords(place: string, epoch: unknown): Uint8Array[] {
  const kept = read()
  const here = kept.filter((one) => one.place === place)
  if (here.length > 0) write(kept.filter((one) => one.place !== place))
  return here.filter((one) => one.epoch === epoch).map(({ update }) => fromText(update))
}
