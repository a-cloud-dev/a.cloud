import { PuzzleIcon, type LucideIcon } from 'lucide-react'
import { Icon } from './Icon'

type Props = { src?: string | null; glyph?: LucideIcon; size?: number }

export function AppMark({ src, glyph = PuzzleIcon, size = 28 }: Props) {
  if (src) return <img data-slot="app-mark" src={src} alt="" width={size} height={size} className="block shrink-0 object-contain" />
  return (
    <span data-slot="app-mark" style={{ width: size, height: size }} className="inline-flex shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground">
      <Icon icon={glyph} size={Math.round(size * 0.6)} />
    </span>
  )
}
