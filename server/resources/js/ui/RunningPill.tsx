import { XIcon } from 'lucide-react'
import { IconButton } from './Button'

type Props = { title: string; note: string; texts: { open: string; end: string }; onOpen: () => void; onEnd: () => void }

export function RunningPill({ title, note, texts, onOpen, onEnd }: Props) {
  return (
    <div data-slot="running-pill" role="group" aria-label={title} className="pointer-events-auto flex h-14 max-w-72 shrink-0 items-center gap-1 self-end rounded-full border border-border bg-popover pr-2 pl-1 text-popover-foreground shadow-lg max-md:mx-3 max-md:mb-22 md:mb-4">
      <button type="button" aria-label={texts.open} title={texts.open} onClick={onOpen} className="flex h-12 min-w-0 cursor-pointer flex-col justify-center rounded-full px-4 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40">
        <span className="max-w-full truncate text-sm font-semibold">{title}</span>
        <span className="max-w-full truncate text-xs text-subtle">{note}</span>
      </button>
      <IconButton small icon={XIcon} label={texts.end} onClick={onEnd} />
    </div>
  )
}
