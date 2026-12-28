import { AppHeader, Button, IconButton, List, ListItem, Menu, Page, Popover, SearchField, Row, SelectionBar, Surface, Tabs, Text, ToggleChip, useState } from '@a-cloud/ui'

const ALL = Array.from({ length: 40 }, (_, at) => String(at + 1))
const LABELS = [{ id: 'harbour', label: 'Harbour' }, { id: 'ropes', label: 'Ropes' }]
const MORE = [
  { id: 'print', label: 'Print', icon: 'print' as const },
  { id: 'delete', label: 'Delete', icon: 'trash' as const, danger: true, separator: true },
]

export function Chosen({ crowded }: { crowded: boolean }) {
  const [chosen, setChosen] = useState<string[]>([])
  const [words, setWords] = useState('')
  const [done, setDone] = useState('nothing')
  const act = (action: string) => setDone(`${action} ${chosen.length}`)
  return (
    <Page title="Letters">
      <AppHeader title="Letters" />
      {chosen.length === 0 ? <SearchField label="Find a letter" value={words} onChange={setWords} /> : null}
      <SelectionBar count={chosen.length} total={ALL.length} onAll={() => setChosen(ALL)} onClear={() => setChosen([])}>
        <IconButton icon="archive" label="Archive" onPress={() => act('archive')} />
        <IconButton icon="star" label="Star" pressed={chosen.length > 1} onPress={() => act('star')} />
        <Menu label="Label" items={LABELS} onChoose={act} />
        {crowded ? (
          <Popover label="Snooze">
            <Text>Until tomorrow</Text>
          </Popover>
        ) : null}
        <Button disabled={chosen.length < 2} onPress={() => act('merge')}>Merge</Button>
        <Button variant="danger" onPress={() => act('spam')}>Report spam</Button>
        <Menu label="More" icon="more" items={MORE} onChoose={act} />
      </SelectionBar>
      <Text tone="muted">{`Last done: ${done}`}</Text>
      <List label="Letters" selectable selected={chosen} onSelect={setChosen}>
        {ALL.map((id) => (
          <ListItem key={id} id={id} title={`Letter ${id}`} description="From the harbour master" />
        ))}
      </List>
    </Page>
  )
}

const SHAPES = {
  tabs: <Tabs label="Kind" items={[{ id: 'all', label: 'All' }, { id: 'new', label: 'New' }]} active="all" onSelect={() => undefined} />,
  chips: (
    <Row gap="small" wrap>
      {['Unread', 'With a file', 'From the harbour', 'This week', 'Starred'].map((label) => (
        <ToggleChip key={label} label={label} pressed={false} onChange={() => undefined} />
      ))}
    </Row>
  ),
  nothing: null,
}

export function Resting({ shape, filled }: { shape: keyof typeof SHAPES; filled: boolean }) {
  const [chosen, setChosen] = useState<string[]>([])
  const [opened, setOpened] = useState('nothing')
  return (
    <Page title="Letters" fill={filled}>
      <AppHeader title="Letters" />
      <SelectionBar count={chosen.length} total={ALL.length} onAll={() => setChosen(ALL)} onClear={() => setChosen([])} resting={SHAPES[shape]}>
        <IconButton icon="archive" label="Archive" onPress={() => setOpened(`archive ${chosen.length}`)} />
        <Button variant="danger" onPress={() => undefined}>Report spam</Button>
      </SelectionBar>
      <List label="Letters" selectable selected={chosen} onSelect={setChosen}>
        {ALL.map((id) => (
          <ListItem
            key={id}
            id={id}
            title={`Letter ${id}`}
            description="From the harbour master"
            leading={[{ kind: 'avatar', name: 'Lea Berg', size: 'medium' }]}
            onPress={() => setOpened(`letter ${id}`)}
            onHold={() => setChosen([...chosen, id])}
          />
        ))}
      </List>
      <Text tone="muted">{`Last opened: ${opened}`}</Text>
    </Page>
  )
}

export function Both() {
  return (
    <Page title="Letters">
      <SelectionBar count={3} total={40} onAll={() => undefined} onClear={() => undefined}>
        <IconButton icon="archive" label="Archive" onPress={() => undefined} />
        <IconButton icon="star" label="Star" pressed onPress={() => undefined} />
        <Menu label="Label" items={LABELS} onChoose={() => undefined} />
        <Button disabled onPress={() => undefined}>Merge</Button>
        <Button variant="danger" onPress={() => undefined}>Report spam</Button>
        <Menu label="More" icon="more" items={MORE} onChoose={() => undefined} />
      </SelectionBar>
      <Surface name="chosen" label="Drawing" height={360} />
    </Page>
  )
}
