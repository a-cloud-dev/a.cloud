import { useRef, type ReactNode } from 'react'
import { ChevronDownIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { useShrinkToFit } from './hooks/useShrinkToFit'
import { Menu } from './Menu'
import { tabClass } from './shadcn/tabs'
import { cn } from './shadcn/utils'

type Props<Tab> = { tabs: readonly Tab[]; active: string | undefined; onChoose: (tab: Tab) => void; children: (shown: readonly Tab[]) => ReactNode }

export function FoldingTabs<Tab extends { id: string; label: string }>({ tabs, active, onChoose, children }: Props<Tab>) {
  const t = useT()
  const row = useRef<HTMLDivElement>(null)
  const leaving = tabs.filter((tab) => tab.id !== active).reverse()
  const folded = useShrinkToFit(row, Math.min(leaving.length, tabs.length - 1), JSON.stringify([active, tabs.map((tab) => tab.label)]))
  const away = tabs.filter((tab) => leaving.indexOf(tab) !== -1 && leaving.indexOf(tab) < folded)
  return (
    <div ref={row} data-slot="tabs" className="flex min-w-40 flex-1 grow-9999 items-center [&>*]:shrink-0 @max-md/head:basis-full @max-md/head:[&>:first-child]:shrink">
      {children(tabs.filter((tab) => !away.includes(tab)))}
      {away.length > 0 ? (
        <Menu
          align="end"
          trigger={
            <button type="button" className={cn(tabClass, 'h-row gap-1 rounded-md')}>
              {t('shell.nav.more')}
              <ChevronDownIcon aria-hidden className="size-4" />
            </button>
          }
          entries={away.map((tab) => ({ id: tab.id, label: tab.label, onSelect: () => onChoose(tab) }))}
        />
      ) : null}
    </div>
  )
}
