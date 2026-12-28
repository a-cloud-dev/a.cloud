import { use } from 'react'
import { PeopleField } from '@/ui/PeopleField'
import { useDraft } from './draft.ts'
import { InProperty } from './property.ts'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'

export function RemotePeopleField({ session, node }: PartProps<'PeopleField'>) {
  const { id, props, events } = node
  const listens = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, listens)
  const inProperty = use(InProperty)
  const files = usePageFiles(session)
  return (
    <PeopleField
      label={props.label}
      value={value}
      onChange={change}
      found={props.found}
      onSearch={sends(session, node)('search', (query: string) => query)}
      most={props.most}
      plain={inProperty}
      placeholder={props.placeholder ?? (inProperty ? '\u2014' : undefined)}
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
