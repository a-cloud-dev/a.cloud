import { splitAtWords } from './markedWords'

export function Marked({ text, words }: { text: string; words: readonly string[] }) {
  return splitAtWords(text, words).map((piece, index) =>
    piece.marked ? (
      <mark key={index} className="rounded-xs bg-selected text-selected-foreground">
        {piece.text}
      </mark>
    ) : (
      <span key={index}>{piece.text}</span>
    ),
  )
}
