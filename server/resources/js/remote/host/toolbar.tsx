import { useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { SearchField } from '@/ui/kit/SearchField'
import { ToggleChip } from '@/ui/kit/ToggleChip'
import { MarkView } from './marks.tsx'
import { useDraft } from './draft.ts'
import type { Session } from './session.ts'

type Bound<K extends 'SearchField' | 'ToggleChip'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }

export function RemoteSearchField({ session, id, props, events }: Bound<'SearchField'>) {
  const t = useT()
  const changes = events.includes('change')
  const submits = events.includes('submit')
  const [shared, change] = useDraft(session, id, props.value, changes)
  const [typed, setTyped] = useState<{ base: string; text: string } | null>(null)
  const value = changes || typed?.base !== props.value ? shared : typed.text
  const edit = (next: string) => (changes ? change(next) : setTyped({ base: props.value, text: next }))
  return (
    <div className={props.wide ? 'w-full min-w-0' : 'w-60 min-w-0'}>
      <SearchField
        label={props.label}
        placeholder={props.placeholder ?? props.label}
        clearLabel={t('search.clear')}
        value={value}
        onChange={edit}
        onClear={() => edit('')}
        inputProps={{ readOnly: !changes && !submits, autoFocus: props.autoFocus }}
        onSubmit={submits ? () => void session.emit(id, 'submit', value) : undefined}
      />
    </div>
  )
}

export function RemoteToggleChip({ session, id, props, events }: Bound<'ToggleChip'>) {
  const [pressed, change] = useDraft(session, id, props.pressed, events.includes('change'))
  const face = props.mark ? <MarkView session={session} mark={props.mark} links={false} /> : undefined
  return <ToggleChip label={props.label} face={face} pressed={pressed} onChange={change} />
}
