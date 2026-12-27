import { Access, Dialog, Page, Section, useFound, useState } from '@a-cloud/ui'

type Who = { id: string; title: string; description?: string; group?: boolean }
type Entry = Who & { role?: string }

const ROLES = [
  { value: 'read', label: 'Can read' },
  { value: 'write', label: 'Can change', description: 'Everything but sharing' },
]
const OWNER: Who = { id: 'user:1', title: 'Anna Weber', description: 'anna' }
const PEOPLE: Who[] = [
  { id: 'user:2', title: 'Pia Nord', description: 'pia' },
  { id: 'user:3', title: 'Lea Nordmann', description: 'lea' },
  { id: 'group:1', title: 'North quay', description: 'Group', group: true },
]

const FIRST: Entry[] = PEOPLE.slice(0, 1).map((who) => ({ ...who, role: 'read' }))

export function Shared() {
  const [entries, setEntries] = useState(FIRST)
  const [readers, setReaders] = useState<Entry[]>([])
  const [isOpen, setOpen] = useState(true)
  const { found, onSearch } = useFound((query: string) => Promise.resolve({ query, people: PEOPLE.filter((who) => who.title.toLowerCase().includes(query.toLowerCase())) }))
  const whoIs = (id: string) => PEOPLE.filter((who) => who.id === id)
  return (
    <Page title="Harbour">
      <Section title="Restrictions">
        <Access label="Can see" entries={readers} empty="Everybody can see this" found={found} onSearch={onSearch} onAdd={({ id }) => setReaders([...readers, ...whoIs(id)])} onRemove={(id) => setReaders(readers.filter((who) => who.id !== id))} />
      </Section>
      <Dialog title="Share the harbour" open={isOpen} onClose={() => setOpen(false)}>
        <Access
          autoFocus
          roles={ROLES}
          owner={OWNER}
          entries={entries}
          found={found}
          onSearch={onSearch}
          onAdd={({ id, role }) => setEntries([...entries, ...whoIs(id).map((who) => ({ ...who, role }))])}
          onRole={({ id, role }) => setEntries(entries.map((who) => (who.id === id ? { ...who, role } : who)))}
          onRemove={(id) => setEntries(entries.filter((who) => who.id !== id))}
        />
      </Dialog>
    </Page>
  )
}
