import { Chart, List, ListItem, Page } from '@a-cloud/ui'

const ROWS = [
  { id: 'a', title: 'Repair the crane at the second berth', epic: 'Harbour in summer', state: 'Open' },
  { id: 'b', title: 'Paint the pier', epic: 'Boats', state: 'In progress' },
  { id: 'c', title: 'Count the ropes', epic: 'Harbour in summer', state: 'Open' },
]

export function Epics() {
  return (
    <Page title="Epics">
      <List label="Tasks" aligned>
        {ROWS.map(({ id, title, epic, state }) => (
          <ListItem
            key={id}
            title={title}
            oneLine
            to={`/epics/${id}`}
            trailing={[
              { kind: 'tag', label: epic, icon: 'bolt', signal: 'violet', signOnNarrow: true },
              { kind: 'chip', label: state, signal: 'blue', signOnNarrow: true },
              { kind: 'avatar', name: 'Lea Berg', showName: true, signOnNarrow: true },
              { kind: 'text', text: `HAR-${id}`, tone: 'muted' },
            ]}
          />
        ))}
      </List>
      <Chart label="Open tasks" kind="line" x={{ kind: 'words', label: 'Day', values: ['Mon', 'Tue', 'Wed'] }} series={[{ id: 'open', label: 'Open', values: [null, 4, null] }]} />
    </Page>
  )
}
