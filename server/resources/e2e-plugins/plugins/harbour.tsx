import { AppHeader, Board, Button, Dialog, Menu, definePlugin, IconButton, NavAction, NavItem, NavSection, Page, Row, Select, SidePanel, Tabs, Text, useState, type IconName, type Mark, type Signal } from '@a-cloud/ui'

type Issue = { key: string; column: string; type: 'story' | 'task' | 'bug'; person: string; title: string; priority: 'medium' | 'low' | 'lowest'; points: number; epic: string; label?: { name: string; signal: Signal } }
type Props = { project: { name: string; colour: string }; sprint: string; issues: Issue[] }

const TYPES: Record<Issue['type'], { icon: IconName; signal: Signal; label: string }> = {
  story: { icon: 'bookmark', signal: 'green', label: 'Story' },
  task: { icon: 'task', signal: 'blue', label: 'Task' },
  bug: { icon: 'bug', signal: 'red', label: 'Bug' },
}

const PRIORITIES: Record<Issue['priority'], { icon: IconName; signal: Signal; label: string }> = {
  medium: { icon: 'priority-medium', signal: 'amber', label: 'Medium' },
  low: { icon: 'priority-low', signal: 'gray', label: 'Low' },
  lowest: { icon: 'priority-lowest', signal: 'gray', label: 'Lowest' },
}

const COLUMNS = [
  { id: 'todo', title: 'To Do', signal: 'gray' as const, add: 'Create in To Do' },
  { id: 'doing', title: 'In Progress', signal: 'amber' as const, add: 'Create in In Progress' },
  { id: 'review', title: 'In Review', signal: 'indigo' as const, add: 'Create in In Review' },
  { id: 'done', title: 'Done', signal: 'green' as const, add: 'Create in Done' },
]

const GROUPS = [
  { value: 'none', label: 'No grouping' },
  { value: 'assignee', label: 'Assignee' },
]

const TABS = ['Backlog', 'Sprint board', 'Issues', 'Roadmap', 'Reports', 'Releases', 'Settings']

function cardOf(issue: Issue) {
  const marks: Mark[] = [
    { kind: 'icon', ...PRIORITIES[issue.priority], framed: true },
    { kind: 'tag', label: String(issue.points) },
    { kind: 'tag', label: issue.epic, strong: true },
    ...(issue.label ? [{ kind: 'tag' as const, label: issue.label.name, signal: issue.label.signal }] : []),
  ]
  return {
    id: issue.key,
    column: issue.column,
    lane: issue.person,
    title: issue.title,
    struck: issue.column === 'done',
    leading: [
      { kind: 'icon' as const, ...TYPES[issue.type] },
      { kind: 'text' as const, text: issue.key, tone: 'muted' as const },
    ],
    trailing: [{ kind: 'avatar' as const, name: issue.person }],
    marks,
  }
}

function Harbour({ project, sprint, issues }: Props) {
  const [cards, setCards] = useState(() => issues.map(cardOf))
  const [group, setGroup] = useState('none')
  const [starred, setStarred] = useState(false)
  const [open, setOpen] = useState('')
  const [moving, setMoving] = useState(false)
  const people = [...new Set(issues.map((issue) => issue.person))]
  return (
    <Page title={project.name} settings="/settings">
      <NavAction label="Create issue" icon="plus" onPress={() => setOpen('new')} />
      <NavSection>
        <NavItem label="Your work" icon="check" to="/work" />
        <NavItem label="Dashboard" icon="board" to="/dashboard" />
        <NavItem label="Notifications" icon="bell" to="/notifications" />
      </NavSection>
      <NavSection title="Projects" action="New project" onAction={() => setOpen('new')}>
        <NavItem label={project.name} colour={project.colour} to="/har" active />
        <NavItem label="All projects" icon="folder" to="/projects" />
      </NavSection>
      <NavSection title="Filters">
        <NavItem label="Search issues" icon="search" to="/search" />
      </NavSection>
      <AppHeader title={project.name} colour={project.colour}>
        <IconButton icon="star" label="Star" pressed={starred} onPress={() => setStarred(!starred)} />
        <Button variant="filled" onPress={() => setOpen('HAR-1')}>Start sprint</Button>
        <Menu label="Project" items={[{ id: 'move', label: 'Move project' }]} onChoose={() => setMoving(true)} />
        <Tabs label={project.name} active="Sprint board" items={TABS.map((tab) => ({ id: tab, label: tab, to: `/har/${tab.replace(' ', '-').toLowerCase()}` }))} />
      </AppHeader>
      <Row gap={2} align="end">
        <Text tone="muted">{sprint}</Text>
        <Select label="Group" value={group} options={GROUPS} onChange={setGroup} />
      </Row>
      <Board
        label="Sprint board"
        columns={COLUMNS}
        cards={cards}
        lanes={group === 'assignee' ? people.map((name) => ({ id: name, title: name, marks: [{ kind: 'avatar' as const, name }] })) : undefined}
        selected={open}
        onOpen={setOpen}
        onAdd={setOpen}
        onMove={(move) => setCards(cards.map((card) => (card.id === move.card ? { ...card, column: move.column, struck: move.column === 'done' } : card)))}
      />
      <Dialog title="Move this project?" open={moving} onClose={() => setMoving(false)} />
      {open ? (
        <SidePanel label={open} onClose={() => setOpen('')}>
          <Text size="large">{cards.find((card) => card.id === open)?.title ?? open}</Text>
        </SidePanel>
      ) : null}
    </Page>
  )
}

definePlugin({ views: { Harbour } })
