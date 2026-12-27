import { AppHeader, List, ListItem, NavAction, Page, SearchField, Table, useState } from '@a-cloud/ui'

const NAMES = ['Pia Nord', 'Lea Nordmann', 'Jonas Wiek', 'Anna Weber']
const COLUMNS = [
  { key: 'name', title: 'Name', grow: true, sortable: true },
  { key: 'mail', title: 'Mail', grow: 'small' as const, hideOnNarrow: true },
  { key: 'phone', title: 'Phone', hideOnNarrow: true },
  { key: 'place', title: 'Place', hideOnNarrow: true },
  { key: 'firm', title: 'Firm', hideOnNarrow: true },
  { key: 'labels', title: 'Labels', hideOnNarrow: true },
]
const PEOPLE = Array.from({ length: 40 }, (_, index) => ({ id: String(index), name: `${NAMES[index % 4] ?? ''} ${index + 1}` }))

type Shape = 'table' | 'headed' | 'list'

export function Register({ shape }: { shape: Shape }) {
  const [page, setPage] = useState(1)
  return (
    <Page title="People">
      <NavAction label="New person" onPress={() => undefined} />
      {shape === 'headed' ? (
        <AppHeader title="People">
          <SearchField label="Search people" value="" onChange={() => undefined} />
        </AppHeader>
      ) : null}
      {shape === 'list' ? (
        <List label="People">
          {PEOPLE.map(({ id, name }) => (
            <ListItem key={id} title={name} actions={[{ id: 'star', icon: 'star', label: 'Star' }]} onAction={() => undefined} />
          ))}
        </List>
      ) : (
        <Table
          label="People"
          columns={COLUMNS}
          selectable
          selected={[]}
          onSelect={() => undefined}
          rows={PEOPLE.map(({ id, name }) => ({
            id,
            to: '/easel',
            cells: [name, { kind: 'text', text: `person${id}@harbour.example`, to: `mailto:person${id}@harbour.example` }, { kind: 'text', text: '+49 30 1234', to: 'tel:+49301234' }, 'North quay', 'Harbour office', 'Crew'],
            actions: [{ id: 'star', icon: 'star', label: 'Star' }],
          }))}
          onAction={() => undefined}
          page={{ from: page * 40 - 39, to: page * 40, total: 120 }}
          onPage={(way) => setPage(page + (way === 'next' ? 1 : -1))}
        />
      )}
    </Page>
  )
}
