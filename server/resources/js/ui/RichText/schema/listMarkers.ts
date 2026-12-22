import type { ListAttrs } from '../model/wire'

const ROMAN: readonly (readonly [number, string])[] = [
  [1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i'],
]

function roman(value: number): string {
  let rest = value
  let out = ''
  for (const [size, letters] of ROMAN) {
    while (rest >= size) {
      out += letters
      rest -= size
    }
  }
  return out
}

function letters(value: number): string {
  let rest = value
  let out = ''
  while (rest > 0) {
    rest -= 1
    out = String.fromCharCode(97 + (rest % 26)) + out
    rest = Math.floor(rest / 26)
  }
  return out
}

export function formatCounter(format: string, value: number): string {
  switch (format) {
    case 'lowerLetter':
      return letters(value)
    case 'upperLetter':
      return letters(value).toUpperCase()
    case 'lowerRoman':
      return roman(value)
    case 'upperRoman':
      return roman(value).toUpperCase()
    default:
      return String(value)
  }
}

const PRIVATE_USE = /[-]/

function bulletGlyph(text: string): string {
  return text.length === 0 || PRIVATE_USE.test(text) ? '•' : text
}

function renderMarker(list: ListAttrs, counters: readonly number[]): string {
  if (list.kind === 'bullet') return bulletGlyph(list.text)
  return list.text.replace(/%(\d)/g, (_, digit: string) => {
    const index = Number(digit) - 1
    return formatCounter(index === list.level ? list.format : 'decimal', counters[index] ?? 1)
  })
}

export type ListEntry = { key: string; level: number; list: ListAttrs }

export function computeMarkers(entries: readonly (ListEntry | null)[]): (string | null)[] {
  const result: (string | null)[] = []
  const byList = new Map<string, number[]>()
  let currentNew = 0
  let previousWasNew = false
  for (const entry of entries) {
    if (!entry) {
      if (previousWasNew) currentNew += 1
      previousWasNew = false
      result.push(null)
      continue
    }
    const isNew = entry.list.numId === null
    const key = isNew ? `new-${currentNew}-${entry.list.kind}-${entry.list.format}` : `id-${entry.list.numId}`
    previousWasNew = isNew
    const counters = byList.get(key) ?? []
    const level = entry.level
    counters[level] = (counters[level] ?? 0) + 1
    counters.length = level + 1
    byList.set(key, counters)
    result.push(renderMarker(entry.list, counters))
  }
  return result
}
