type Piece = { text: string; marked: boolean }

export function pieces(text: string, marks: readonly (readonly [number, number])[]): Piece[] {
  const letters = Array.from(text)
  const out: Piece[] = []
  let at = 0
  for (const [from, to] of [...marks].sort((a, b) => a[0] - b[0])) {
    if (from < at || to <= from) continue
    if (from > at) out.push({ text: letters.slice(at, from).join(''), marked: false })
    out.push({ text: letters.slice(from, to).join(''), marked: true })
    at = to
  }
  if (at < letters.length) out.push({ text: letters.slice(at).join(''), marked: false })
  return out
}
