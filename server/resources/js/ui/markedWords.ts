export type Piece = { text: string; marked: boolean }

const literal = (word: string) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

export function splitAtWords(text: string, words: readonly string[]): Piece[] {
  const sought = words.filter((word) => word.trim() !== '').sort((a, b) => b.length - a.length)
  if (sought.length === 0) return [{ text, marked: false }]
  const found = new RegExp(`(?<![\\p{L}\\p{N}])(${sought.map(literal).join('|')})`, 'giu')
  return text
    .split(found)
    .map((piece, index) => ({ text: piece, marked: index % 2 === 1 }))
    .filter((piece) => piece.text !== '')
}
