import type { PropsOf } from '@a-cloud/ui/contract'
import { Button } from '@/ui/Button'
import { SignalPicker } from '@/ui/kit/SignalPicker'
import { useDraft } from './draft.ts'
import type { PartProps } from './part.ts'
import type { Session } from './session.ts'

export function RemoteColourField({ session, node }: PartProps<'ColourField'>) {
  const { id, props, events } = node
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return <SignalPicker label={props.label} value={value} options={props.options} disabled={props.disabled || !listens} onChange={change} />
}

export function sectionButtons(session: Session, id: number, actions: PropsOf<'Section'>['actions'], events: readonly string[]) {
  return actions?.map((action) => (
    <Button key={action.id} variant={action.primary ? 'filled' : 'text'} compact disabled={action.disabled || !events.includes('action')} onClick={() => void session.emit(id, 'action', action.id)}>
      {action.label}
    </Button>
  ))
}
