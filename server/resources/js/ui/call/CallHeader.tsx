import type { ReactNode } from 'react'
import { IconButton } from '../Button'
import { cn } from '../cn'
import { useCallTimer } from '../hooks/useCallTimer'
import { ACTION_ICONS } from './actionIcons'
import { actionsAt } from './actions'
import type { CallAction } from './types'

type Props = { title: string; connectedAt: number | null; actions: readonly CallAction[]; tall: boolean; children?: ReactNode }

export function CallHeader({ title, connectedAt, actions, tall, children }: Props) {
  const elapsed = useCallTimer(connectedAt)
  return (
    <header className={cn('flex shrink-0 items-center gap-3 border-b border-border px-4', tall ? 'h-16' : 'h-toolbar max-md:px-3')}>
      <div className="flex min-w-0 flex-1 items-center gap-2">
        <h1 className="truncate text-base font-semibold">{title}</h1>
        <span className="text-sm text-muted-foreground tabular-nums">{elapsed}</span>
        {actionsAt(actions, 'title').map((action) => (
          <IconButton key={action.id} icon={ACTION_ICONS[action.icon]} label={action.label} small onClick={action.onRun} />
        ))}
      </div>
      {children}
    </header>
  )
}
