import { List, ListItem, Page, Text, useState } from '@a-cloud/ui'

const TOTAL = 45
const ROWS = 20
const SHIPS = Array.from({ length: TOTAL }, (_, at) => `Ship ${at + 1}`)

export function Leafed({ moved }: { moved: boolean }) {
  const [first, setFirst] = useState(0)
  const [chosen, setChosen] = useState<string[]>([])
  const shown = SHIPS.slice(first, first + ROWS)
  const page = { from: first + 1, to: first + shown.length, total: TOTAL }
  return (
    <Page title="Ships">
      <List label="Ships" page={page} onPage={(turn) => setFirst(turn === 'next' ? first + ROWS : first - ROWS)} {...(moved ? { id: 'ships', selectable: true, selected: chosen, onSelect: setChosen } : {})}>
        {shown.map((ship) => (
          <ListItem key={ship} id={ship} title={ship} />
        ))}
      </List>
      <Text>{`Chosen: ${chosen.length}`}</Text>
    </Page>
  )
}
