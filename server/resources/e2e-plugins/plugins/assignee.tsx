import { Page, PeopleField, Properties, Property, Select, useFound, useState, type Person } from '@a-cloud/ui'

const PEOPLE: Person[] = [
  { id: '1', title: 'Pia Nord', description: 'You' },
  { id: '2', title: 'Lea Berg', description: 'lea@example.com' },
  { id: '3', title: 'Leon Falk', description: 'leon@example.com' },
]
const answer = (query: string) => Promise.resolve({ query, people: PEOPLE.filter(({ title }) => title.toLowerCase().includes(query.toLowerCase())) })

const LONG: Person = { id: '9', title: 'Alexandrina Wilhelmine von Hohenstein-Bartenberg', description: 'alexandrina@example.com' }

export function Assignee({ long }: { long: boolean }) {
  const [value, setValue] = useState<Person[]>(long ? [LONG] : [])
  const { found, onSearch } = useFound(answer)
  return (
    <Page title="Issue">
      <Properties>
        <Property label="Status">
          <Select label="Status" value="open" options={[{ value: 'open', label: 'Open' }]} />
        </Property>
        <Property label="Assignee">
          <PeopleField label="Assignee" most={1} suggestedOnly value={value} onChange={setValue} found={found} onSearch={onSearch} />
        </Property>
      </Properties>
    </Page>
  )
}
