import { useEffect, useEffectEvent, useState } from 'react'
import type { PropsOf } from '@a-cloud/ui/contract'
import { AccessEntries } from '@/ui/access/AccessEntries'
import { AddAccess } from '@/ui/access/AddAccess'
import type { AccessTarget } from '@/ui/access/types'
import { useDebounced } from '@/ui/hooks/debounce'
import { sends, usePageFiles, type PartProps } from './part.ts'
import { fileAddress } from './session.ts'

type Who = PropsOf<'Access'>['entries'][number]

const PAUSE_MS = 160

export default function RemoteAccess({ session, node }: PartProps<'Access'>) {
  const { label, roles = [], owner, entries, total = 0, empty, found, disabled, autoFocus, first } = node.props
  const files = usePageFiles(session)
  const on = sends(session, node)
  const [query, setQuery] = useState('')
  const [chosen, setChosen] = useState<string>()
  const [added, setAdded] = useState<string>()
  const wanted = query.trim()
  const settled = useDebounced(wanted, PAUSE_MS)
  const search = useEffectEvent((words: string) => on('search', (asked: string) => asked)?.(words))
  useEffect(() => {
    if (settled !== '') search(settled)
  }, [settled])

  const targetOf = (who: Who): AccessTarget => ({ key: who.id, name: who.title, note: who.description, picture: who.group ? 'group' : 'person', src: fileAddress(files, who.file) })
  const taken = new Set([...entries, ...(owner ? [owner] : [])].map((who) => who.id))
  if (added !== undefined && taken.has(added)) {
    setAdded(undefined)
    setQuery('')
  }
  const matches = wanted !== '' && found?.query.trim() === wanted ? found.people.filter((who) => !taken.has(who.id)).map(targetOf) : null
  const role = roles.some((one) => one.value === chosen) ? chosen : (roles.find((one) => one.value === first) ?? roles[0])?.value
  const add = on('add', (id: string) => ({ id, ...(role !== undefined && { role }) }))
  return (
    <div className="flex flex-col gap-4">
      {add ? (
        <AddAccess
          roles={roles}
          query={query}
          matches={matches}
          newRole={role}
          disabled={disabled}
          autoFocus={autoFocus}
          onQuery={setQuery}
          onNewRole={setChosen}
          onAdd={(id) => {
            add(id)
            setAdded(id)
          }}
        />
      ) : null}
      <AccessEntries
        heading={label}
        roles={roles}
        entries={entries.map((who) => ({ ...targetOf(who), role: who.role }))}
        owner={owner && targetOf(owner)}
        others={total - entries.length}
        empty={empty}
        disabled={disabled}
        onRole={on('role', (id: string, next: string) => ({ id, role: next }))}
        onRemove={on('remove', (id: string) => id)}
      />
    </div>
  )
}
