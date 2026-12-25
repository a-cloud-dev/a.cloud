import type { Place } from './ownPlace'

const LONGEST_MS = 30_000

const left = new Map<string, { at: Place; until: number }>()

export function comesBackTo(text: string, at: Place): void {
  left.set(text, { at, until: Date.now() + LONGEST_MS })
}

export function placeLeftIn(text: string): Place | null {
  const held = left.get(text)
  left.delete(text)
  return held && held.until > Date.now() ? held.at : null
}
