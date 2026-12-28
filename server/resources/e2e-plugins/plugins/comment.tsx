import { Page, RichText, Text, useFound, useState, type Doc } from '@a-cloud/ui'

type Asked = { kind: 'mention' | 'issue'; query: string }

const PEOPLE = ['Lea Berg', 'Leon Falk', 'Pia Nord'].map((name, at) => ({ id: at + 1, label: name, text: name }))
export const answer = ({ kind, query }: Asked) => Promise.resolve({ kind, query, hits: kind === 'mention' ? PEOPLE.filter(({ label }) => label.toLowerCase().includes(query.toLowerCase())) : [] })

export function Comment() {
  const [value, setValue] = useState<Doc | null>(null)
  const { found, onSearch } = useFound(answer)
  return (
    <Page title="Comment">
      <RichText variant="field" tools="below" label="Comment" value={value} onChange={setValue} found={found} onSearch={onSearch} />
      <Text>{JSON.stringify(value).slice(0, 400)}</Text>
    </Page>
  )
}
