import { UsersRoundIcon } from 'lucide-react'
import { IconButton } from '../Button'
import { Icon } from '../Icon'
import { useCallTimer } from '../hooks/useCallTimer'
import { StatusChip } from '../kit/StatusChip'
import { ACTION_ICONS } from './actionIcons'
import { actionsAt } from './actions'
import type { CallAction, CallLabels } from './types'

type Props = { title: string; compact: boolean; connectedAt: number | null; peopleCount: number; actions: readonly CallAction[]; labels: CallLabels; onPeople: () => void }

function SmallActions({ actions }: { actions: readonly CallAction[] }) {
  return actions.map((action) => <IconButton key={action.id} icon={ACTION_ICONS[action.icon]} label={action.label} small onClick={action.onRun} />)
}

export function CallTopBar({ title, compact, connectedAt, peopleCount, actions, labels, onPeople }: Props) {
  const elapsed = useCallTimer(connectedAt)
  const chip = <StatusChip tone={connectedAt !== null ? 'success' : 'neutral'} label={connectedAt !== null ? elapsed : labels.live} />
  if (compact) {
    return (
      <div className="flex h-10 shrink-0 items-center justify-between gap-2 px-3 pt-1">
        {chip}
        <span className="inline-flex items-center gap-1 rounded-full bg-sidebar px-2 py-0.5 text-xs font-medium text-muted-foreground tabular-nums">
          <Icon icon={UsersRoundIcon} size={13} />
          {peopleCount}
        </span>
      </div>
    )
  }
  return (
    <header className="flex h-12 shrink-0 items-center justify-between gap-3 px-4 pt-1">
      <div className="flex min-w-0 items-center gap-2.5">
        {chip}
        <span className="truncate text-sm font-semibold">{title}</span>
        <SmallActions actions={actionsAt(actions, 'title')} />
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        <span className="inline-flex items-center gap-1 rounded-full bg-sidebar px-2.5 py-1 text-xs font-medium text-muted-foreground tabular-nums max-sm:hidden">
          <Icon icon={UsersRoundIcon} size={14} />
          {peopleCount}
        </span>
        <SmallActions actions={actionsAt(actions, 'top')} />
        <IconButton icon={UsersRoundIcon} label={labels.people} small className="sm:hidden" onClick={onPeople} />
      </div>
    </header>
  )
}
