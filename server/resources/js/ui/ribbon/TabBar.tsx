import type { RibbonTab } from '@a-cloud/ui/ribbon'
import { Button } from '../Button'
import { SIGNAL_BG } from '../theme/signal'
import { cn } from '../shadcn/utils'
import { tabKeys } from '../hooks/useTabKeys'

type Props = { tabs: readonly RibbonTab[]; active: string | undefined; panel: string; label: string; file?: string; onFile: () => void; onPick: (id: string) => void; onFold?: () => void }

export function TabBar({ tabs, active, panel, label, file, onFile, onPick, onFold }: Props) {
  return (
    <div role="tablist" aria-label={label} data-ribbon-tabs onKeyDown={tabKeys} className="flex min-w-0 items-center gap-0.5 overflow-x-auto px-2">
      {file ? (
        <Button variant="filled" compact data-tip={file} className="mr-1 h-7" onClick={onFile}>
          {file}
        </Button>
      ) : null}
      {tabs.map((tab) => {
        const selected = tab.id === active
        return (
          <button
            key={tab.id}
            type="button"
            role="tab"
            data-tip={tab.tip ?? tab.label}
            data-context={tab.context?.name}
            aria-selected={selected}
            aria-controls={panel}
            aria-label={tab.context ? `${tab.context.name}: ${tab.label}` : undefined}
            tabIndex={selected ? 0 : -1}
            onClick={() => onPick(tab.id)}
            onDoubleClick={onFold}
            className={cn('relative flex h-8 shrink-0 cursor-pointer items-center gap-1.5 border-b-2 px-2.5 text-sm whitespace-nowrap outline-none focus-visible:bg-accent', selected ? 'border-primary font-medium text-foreground' : 'border-transparent text-muted-foreground hover:text-foreground')}
          >
            {tab.context ? <span aria-hidden className={cn('size-2 rounded-full', SIGNAL_BG[tab.context.colour])} /> : null}
            {tab.label}
          </button>
        )
      })}
    </div>
  )
}
