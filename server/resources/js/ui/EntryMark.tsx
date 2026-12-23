import { PuzzleIcon } from 'lucide-react'
import { Icon } from './Icon'
import { pluginGlyph } from './pluginIcons'

export function EntryMark({ icon, size = 28 }: { icon: string; size?: number }) {
  return (
    <span data-slot="app-mark" style={{ width: size, height: size }} className="inline-flex shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground">
      <Icon icon={pluginGlyph(icon) ?? PuzzleIcon} size={Math.round(size * 0.6)} />
    </span>
  )
}
