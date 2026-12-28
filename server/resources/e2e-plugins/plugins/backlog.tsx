import { List, ListItem, Menu, Page, Text, useState } from '@a-cloud/ui'

const STATES = [
  { value: 'open', label: 'Open', mark: { kind: 'chip', label: 'Open', signal: 'blue' } },
  { value: 'done', label: 'Done', mark: { kind: 'chip', label: 'Done', signal: 'green' } },
] as const
const PEOPLE = ['Lea Berg', 'Pia Nord'].map((name) => ({ value: name, label: name, mark: { kind: 'avatar', name } as const }))
const FIRST = ['Repair the crane', 'Paint the pier', 'Count the ropes'].map((title, at) => ({ id: `i${at}`, title, points: String(at + 1), state: 'open', due: '2026-07-01', who: 'Lea Berg' }))
const WORDS = `/not an address: ${'a long message '.repeat(400)}end`

export function Backlog() {
  const [issues, setIssues] = useState(FIRST)
  const [told, setTold] = useState('Nothing yet')
  const move = ({ items, before }: { items: string[]; before: string | null }) => {
    const moving = issues.filter((issue) => items.includes(issue.id))
    const rest = issues.filter((issue) => !items.includes(issue.id))
    const at = before === null ? rest.length : rest.findIndex((issue) => issue.id === before)
    setIssues([...rest.slice(0, at), ...moving, ...rest.slice(at)])
    setTold(`moved ${items.join()}`)
  }
  return (
    <Page title="Backlog">
      <Text>{told}</Text>
      <Menu label="Message" icon="more" items={[{ id: 'copy', label: 'Copy text', copy: { text: WORDS } }]} />
      <List
        id="backlog"
        label="Backlog"
        aligned
        choices={[{ key: 'points', title: 'Points' }, { key: 'state', title: 'Status', choices: [...STATES] }, { key: 'due', title: 'Due' }, { key: 'who', title: 'Assignee', choices: PEOPLE }]}
        onMove={move}
        onEdit={({ item, key, text }) => {
          setTold(`${item} ${key} ${text}`)
          setIssues(issues.map((issue) => (issue.id === item ? { ...issue, [key]: text } : issue)))
        }}
      >
        {issues.map(({ id, title, points, state, due, who }) => (
          <ListItem
            key={id}
            id={id}
            title={title}
            oneLine
            onPress={() => setTold(`opened ${id}`)}
            trailing={[{ key: 'points', text: points, edit: true }, { key: 'state', value: state }, { key: 'due', day: due === '' ? null : due, hideOnNarrow: true }, { key: 'who', value: who }]}
          />
        ))}
      </List>
    </Page>
  )
}
