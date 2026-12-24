import { useSyncExternalStore } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { useT } from '@/i18n'
import { PeopleField } from '@/ui/PeopleField'
import { useDraft } from './draft.ts'
import { fileAddress, type Session } from './session.ts'

type Props = { session: Session; id: number; props: PropsOf<'PeopleField'>; events: readonly string[] }

export function RemotePeopleField({ session, id, props, events }: Props) {
  const t = useT()
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  const files = useSyncExternalStore(session.subscribe, session.pageFiles)
  return (
    <PeopleField
      label={props.label}
      value={value}
      onChange={change}
      found={props.found}
      onSearch={events.includes('search') ? (query) => void session.emit(id, 'search', query) : undefined}
      placeholder={props.placeholder}
      hint={props.hint}
      error={props.error}
      suggestedOnly={props.suggestedOnly}
      disabled={props.disabled || !listens}
      autoFocus={props.autoFocus}
      line={props.variant === 'line'}
      picture={(person) => fileAddress(files, person.file)}
      texts={{
        remove: (name) => t('plugin.people.remove', { name }),
        invalid: (name) => t('plugin.people.invalid', { name }),
        added: (name) => t('plugin.people.added', { name }),
        removed: (name) => t('plugin.people.removed', { name }),
        chosen: t('plugin.people.chosen', { label: props.label }),
        suggestions: t('plugin.people.suggestions'),
      }}
    />
  )
}
