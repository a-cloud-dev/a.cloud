import type { ReactNode } from 'react'
import { useT } from '@/i18n'
import { XIcon } from 'lucide-react'
import { IconButton } from './Button'

type Props = { mark: ReactNode; title: string; note: string; onOpen: () => void; onEnd: () => void }

export function RunningPill({ mark, title, note, onOpen, onEnd }: Props) {
  const t = useT()
  const back = t('plugin.dock.back', { title })
  return (
    <div data-slot="running-pill" role="group" aria-label={title} className="pointer-events-auto flex h-14 max-w-72 shrink-0 items-center gap-1 self-end rounded-full border border-border bg-popover pr-2 pl-1 text-popover-foreground shadow-lg max-md:mx-3 max-md:mb-22 md:mb-4">
      <button type="button" aria-label={back} title={back} onClick={onOpen} className="flex h-12 min-w-0 cursor-pointer items-center gap-2 rounded-full pr-3 pl-2 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/40">
        {mark}
        <span className="flex min-w-0 flex-col">
          <span className="truncate text-sm font-semibold">{title}</span>
          <span className="truncate text-xs text-subtle">{note}</span>
        </span>
      </button>
      <IconButton small icon={XIcon} label={t('plugin.dock.end', { title })} onClick={onEnd} />
    </div>
  )
}
