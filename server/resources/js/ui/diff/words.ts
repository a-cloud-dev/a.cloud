export type Part = { kind: 'same' | 'added' | 'removed'; text: string }

const MOST_CHANGES = 2000

const wordsOf = (text: string) => text.match(/\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu) ?? []

const of = (reach: Int32Array, index: number) => reach[index] ?? 0

function trace(a: readonly string[], b: readonly string[]): Int32Array[] | null {
  const most = Math.min(a.length + b.length, MOST_CHANGES)
  const reach = new Int32Array(2 * most + 3)
  const rounds: Int32Array[] = []
  const at = (k: number) => k + most + 1
  for (let d = 0; d <= most; d += 1) {
    rounds.push(reach.slice(at(-d - 1), at(d + 1) + 1))
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && of(reach, at(k - 1)) < of(reach, at(k + 1))) ? of(reach, at(k + 1)) : of(reach, at(k - 1)) + 1
      while (x < a.length && x - k < b.length && a[x] === b[x - k]) x += 1
      reach[at(k)] = x
      if (x >= a.length && x - k >= b.length) return rounds
    }
  }
  return null
}

function steps(a: readonly string[], b: readonly string[]): Part[] {
  const rounds = trace(a, b)
  if (!rounds) return [...a.map((text): Part => ({ kind: 'removed', text })), ...b.map((text): Part => ({ kind: 'added', text }))]
  const found: Part[] = []
  let x = a.length
  let y = b.length
  for (let d = rounds.length - 1; d >= 0; d -= 1) {
    const before = rounds[d] ?? new Int32Array()
    const at = (k: number) => of(before, k + d + 1)
    const k = x - y
    const down = k === -d || (k !== d && at(k - 1) < at(k + 1))
    const fromX = d === 0 ? 0 : at(down ? k + 1 : k - 1)
    const fromY = d === 0 ? 0 : fromX - (down ? k + 1 : k - 1)
    const startX = d === 0 ? 0 : down ? fromX : fromX + 1
    while (x > startX && y > startX - k) {
      found.push({ kind: 'same', text: a[x - 1] ?? '' })
      x -= 1
      y -= 1
    }
    if (d > 0) found.push(down ? { kind: 'added', text: b[fromY] ?? '' } : { kind: 'removed', text: a[fromX] ?? '' })
    x = fromX
    y = fromY
  }
  return found.reverse()
}

const isGap = (part: Part | undefined) => part?.kind === 'same' && part.text.trim() === ''

function grouped(parts: readonly Part[]): Part[] {
  const result: Part[] = []
  let removed = ''
  let added = ''
  const push = (kind: Part['kind'], text: string) => {
    const last = result.at(-1)
    if (last?.kind === kind) result[result.length - 1] = { kind, text: last.text + text }
    else if (text !== '') result.push({ kind, text })
  }
  const flush = () => {
    push('removed', removed)
    push('added', added)
    removed = ''
    added = ''
  }
  parts.forEach((part, index) => {
    const next = parts[index + 1]
    if (part.kind === 'removed') removed += part.text
    else if (part.kind === 'added') added += part.text
    else if (isGap(part) && removed !== '' && added !== '' && next !== undefined && next.kind !== 'same') {
      removed += part.text
      added += part.text
    } else {
      flush()
      push('same', part.text)
    }
  })
  flush()
  return result
}

export function diffWords(before: string, after: string): Part[] {
  return grouped(steps(wordsOf(before), wordsOf(after)))
}
