import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { IconButton } from './Button'
import { cn } from './cn'

export type Pages = { range: string; previous?: () => void; next?: () => void }

export function Paging({ range, previous, next, ruled = false }: Pages & { ruled?: boolean }) {
  const t = useT()
  return (
    <div data-slot="paging" className={cn('flex h-row shrink-0 items-center justify-end gap-1 px-2 text-xs text-muted-foreground tabular-nums group-data-round-action/shell:pr-18', ruled && 'border-t border-border')}>
      <span className="mr-2">{range}</span>
      <IconButton small icon={ChevronLeftIcon} label={t('plugin.table.previous')} disabled={!previous} onClick={() => previous?.()} />
      <IconButton small icon={ChevronRightIcon} label={t('plugin.table.next')} disabled={!next} onClick={() => next?.()} />
    </div>
  )
}
