import type { PropsOf } from '@a-cloud/ui/contract'
import { Button } from '@/ui/Button'
import type { Session } from './session.ts'

export function sectionButtons(session: Session, id: number, actions: PropsOf<'Section'>['actions'], events: readonly string[]) {
  return actions?.map((action) => (
    <Button key={action.id} variant={action.primary ? 'filled' : 'text'} compact disabled={action.disabled || !events.includes('action')} onClick={() => void session.emit(id, 'action', action.id)}>
      {action.label}
    </Button>
  ))
}
