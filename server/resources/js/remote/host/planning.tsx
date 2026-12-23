import type { PropsOf } from '@a-cloud/ui/contract'
import { Button } from '@/ui/Button'
import { SignalPicker } from '@/ui/kit/SignalPicker'
import { useDraft } from './draft.ts'
import type { Session } from './session.ts'

type Bound<K extends 'ColourField'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }

export function RemoteColourField({ session, id, props, events }: Bound<'ColourField'>) {
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  return <SignalPicker label={props.label} value={value} options={props.options} disabled={props.disabled || !listens} onChange={change} />
}

export function sectionButtons(session: Session, id: number, actions: PropsOf<'Section'>['actions'], events: readonly string[]) {
  return actions?.map((action) => (
    <Button key={action.id} variant="text" compact disabled={action.disabled || !events.includes('action')} onClick={() => void session.emit(id, 'action', action.id)}>
      {action.label}
    </Button>
  ))
}
