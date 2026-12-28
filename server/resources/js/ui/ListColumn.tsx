import type { ReactNode } from 'react'
import { ROUND_ACTION_ROOM } from './RoundAction'
import { cn } from './shadcn/utils'
import { ResizablePane } from './ResizablePane'

const WIDTH = { default: 300, min: 240, max: 480 }

type Props = { label: string; storageKey: string; actions?: ReactNode; full: boolean; hidden: boolean; bare?: boolean; children: ReactNode }

export function ListColumn({ label, storageKey, actions, full, hidden, bare = false, children }: Props) {
  return (
    <ResizablePane
      as="section"
      data-testid="list-column"
      data-beside
      storageKey={storageKey}
      side="left"
      defaultWidth={WIDTH.default}
      minWidth={WIDTH.min}
      maxWidth={WIDTH.max}
      disabled={full}
      aria-label={label}
      className={cn('min-h-0 bg-background', full ? 'min-w-0 flex-1 shrink' : 'border-r border-border', hidden && 'hidden')}
    >
      {bare ? (
        <>
          <h2 className="sr-only">{label}</h2>
          {children}
        </>
      ) : (
      <div className={cn('scroll-thin flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-2 [&>*]:shrink-0 [&_[data-slot=item-text]]:basis-24', ROUND_ACTION_ROOM)}>
        <header className="flex min-h-control items-center gap-2 pr-0 pl-2">
          <h2 title={label} className="min-w-0 flex-1 truncate text-base font-semibold">{label}</h2>
          {actions}
        </header>
        {children}
      </div>
      )}
    </ResizablePane>
  )
}
