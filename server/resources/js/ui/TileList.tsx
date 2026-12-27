import { useEffect, type ReactNode } from 'react'
import { useT } from '@/i18n'
import { useScrollReach } from './hooks/useScrollReach'
import { ScrollArrows } from './ScrollArrows'
import { cn } from './shadcn/utils'
import { walkTiles } from './tileKeys'

const WHOLE = 'grid-cols-[repeat(auto-fill,minmax(min(10rem,100%),1fr))]'
const LINE = 'auto-cols-[minmax(9rem,10rem)] grid-flow-col snap-x scroll-px-1 overflow-x-auto scrollbar-none'

type Props = { children: readonly ReactNode[]; label?: string; line?: boolean }

export function TileList({ children, label, line = false }: Props) {
  const t = useT()
  const { ref, reach, scroll } = useScrollReach(line ? children.length : -1)
  useEffect(() => (ref.current ? walkTiles(ref.current) : undefined), [ref])
  return (
    <div className="relative -m-1 min-w-0">
      <ul ref={ref} aria-label={label} className={cn('grid gap-3 p-1 *:snap-start', line ? LINE : WHOLE)}>
        {children}
      </ul>
      {line ? <ScrollArrows reach={reach} back={t('common.previous')} forward={t('common.next')} onScroll={scroll} pointerOnly /> : null}
    </div>
  )
}
