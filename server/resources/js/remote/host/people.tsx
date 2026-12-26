import { PeopleField } from '@/ui/PeopleField'
import { useDraft } from './draft.ts'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'

export function RemotePeopleField({ session, node }: PartProps<'PeopleField'>) {
  const { id, props, events } = node
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  const files = usePageFiles(session)
  return (
    <PeopleField
      label={props.label}
      value={value}
      onChange={change}
      found={props.found}
      onSearch={sends(session, node)('search', (query: string) => query)}
      placeholder={props.placeholder}
      hint={props.hint}
      error={props.error}
      suggestedOnly={props.suggestedOnly}
      disabled={props.disabled || !listens}
      autoFocus={props.autoFocus}
      line={props.variant === 'line'}
      picture={(person) => fileAddress(files, person.file)}
    />
  )
}
