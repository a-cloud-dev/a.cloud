import { RoundButton } from '../kit/RoundButton'
import { ACTION_ICONS } from './actionIcons'
import { badgeText } from './actions'
import type { CallAction } from './types'

export function ActionButton({ action, wideOnly }: { action: CallAction; wideOnly: boolean }) {
  const { label, icon, pressed, badge = 0, onRun } = action
  return (
    <span className={wideOnly ? 'relative inline-flex max-sm:hidden' : 'relative inline-flex'}>
      <RoundButton icon={ACTION_ICONS[icon]} tone={pressed ? 'active' : 'neutral'} label={label} pressed={pressed} onClick={onRun} />
      {badge > 0 ? (
        <span className="pointer-events-none absolute -top-1 -right-1 min-w-4 rounded-full bg-primary px-1 text-center text-xs font-medium text-primary-foreground tabular-nums">{badgeText(badge)}</span>
      ) : null}
    </span>
  )
}
