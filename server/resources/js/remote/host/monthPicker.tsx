import { MonthPicker } from '@/ui/MonthPicker'
import { useDraft } from './draft.ts'
import type { PartProps } from './part.ts'

export default function RemoteMonthPicker({ session, node: { id, props, events } }: PartProps<'MonthPicker'>) {
  const [value, change] = useDraft(session, id, props.value, events.includes('change'))
  return <MonthPicker {...props} value={value} onChange={change} />
}
