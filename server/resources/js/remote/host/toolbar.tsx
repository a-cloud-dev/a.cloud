import { useT } from '@/i18n'
import { SearchField } from '@/ui/kit/SearchField'
import { ToggleChip } from '@/ui/kit/ToggleChip'
import { MarkView } from './marks.tsx'
import { useDraft, useSent } from './draft.ts'
import type { PartProps } from './part.ts'

export function RemoteSearchField({ session, node }: PartProps<'SearchField'>) {
  const { id, props, events } = node
  const t = useT()
  const changes = events.includes('change')
  const submits = events.includes('submit')
  const [value, change] = useSent(session, props.value, (next: string) => (changes ? session.emit(id, 'change', next) : null), 'typed')
  const submit = () => (changes ? void session.emit(id, 'submit', value) : change(value, session.emit(id, 'submit', value)))
  return (
    <div className={props.wide ? 'w-full min-w-0' : 'w-60 min-w-0'}>
      <SearchField
        label={props.label}
        placeholder={props.placeholder ?? props.label}
        clearLabel={t('search.clear')}
        value={value}
        onChange={(next) => change(next)}
        onClear={() => change('')}
        inputProps={{ readOnly: !changes && !submits, autoFocus: props.autoFocus }}
        onSubmit={submits ? submit : undefined}
      />
    </div>
  )
}

export function RemoteToggleChip({ session, node }: PartProps<'ToggleChip'>) {
  const { id, props, events } = node
  const [pressed, change] = useDraft(session, id, props.pressed, events.includes('change'))
  const face = props.mark ? <MarkView session={session} mark={props.mark} links={false} /> : undefined
  return <ToggleChip label={props.label} face={face} pressed={pressed} onChange={change} />
}
