import type { ReactNode } from 'react'
import { ArrowLeftIcon } from 'lucide-react'
import { IconButton } from './Button'
import { cn } from './shadcn/utils'
import { ResizablePane } from './ResizablePane'

const WIDTH = { default: 300, min: 240, max: 480 }

type Props = { label: string; storageKey: string; actions?: ReactNode; full: boolean; hidden: boolean; children: ReactNode }

export function ListColumn({ label, storageKey, actions, full, hidden, children }: Props) {
  return (
    <ResizablePane
      as="section"
      data-testid="list-column"
      storageKey={storageKey}
      side="left"
      defaultWidth={WIDTH.default}
      minWidth={WIDTH.min}
      maxWidth={WIDTH.max}
      disabled={full}
      aria-label={label}
      className={cn('min-h-0 bg-background', full ? 'min-w-0 flex-1 shrink' : 'border-r border-border', hidden && 'hidden')}
    >
      <header className="flex h-toolbar shrink-0 items-center gap-2 border-b border-border pr-2 pl-4">
        <h2 title={label} className="min-w-0 flex-1 truncate text-base font-semibold">{label}</h2>
        {actions}
      </header>
      <div className="scroll-thin flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-2 [&>*]:shrink-0 [&_[data-slot=item-text]]:basis-24">
        {children}
      </div>
    </ResizablePane>
  )
}

export function ColumnBack({ label, title, onBack }: { label: string; title: string; onBack: () => void }) {
  return (
    <div className="flex h-toolbar shrink-0 items-center gap-2 border-b border-border px-2">
      <IconButton icon={ArrowLeftIcon} label={label} onClick={onBack} />
      <span className="min-w-0 truncate text-sm font-medium">{title}</span>
    </div>
  )
}
