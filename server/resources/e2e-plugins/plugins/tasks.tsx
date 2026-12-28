import { useState } from 'react'
import { Button, Page, Row, Table, Text, TextField, type Mark } from '@a-cloud/ui'

type Choice = { value: string; label: string; mark?: Mark; signal?: 'red' | 'amber' | 'gray' }
type Task = { id: string; title: string; state: string; priority: string; person: string; due: string | null }

const STATES: Choice[] = [
  { value: 'open', label: 'Open', mark: { kind: 'chip', label: 'Open', signal: 'blue' } },
  { value: 'doing', label: 'In progress', mark: { kind: 'chip', label: 'In progress', signal: 'amber' } },
  { value: 'done', label: 'Done', mark: { kind: 'chip', label: 'Done', signal: 'green' } },
]
const PRIORITIES: Choice[] = [{ value: 'high', label: 'High', signal: 'red' }, { value: 'normal', label: 'Normal', signal: 'gray' }]
const NAMES = ['Anna Weber', 'Cem Aydin', 'Ella Brandt', 'Finn Oster', 'Ida Falk', 'Jonas Wiek', 'Lea Berg', 'Mara Lund', 'Nils Holm', 'Pia Nord', 'Tom Reyes', 'Uta Klein']
const PEOPLE: Choice[] = NAMES.map((name) => ({ value: name, label: name, mark: { kind: 'avatar', name } }))
const COLUMNS = [
  { key: 'title', title: 'Task', grow: true },
  { key: 'state', title: 'Status', choices: STATES },
  { key: 'priority', title: 'Priority', choices: PRIORITIES, hideOnNarrow: true },
  { key: 'person', title: 'Person', choices: PEOPLE, hideOnNarrow: true },
  { key: 'due', title: 'Due' },
]
const START: Task[] = Array.from({ length: 200 }, (_, at) => ({ id: String(at), title: `Task ${at + 1}`, state: 'open', priority: 'normal', person: NAMES[at % NAMES.length] ?? '', due: at % 2 === 0 ? '2027-01-09' : null }))

export function Tasks() {
  const [tasks, setTasks] = useState(START)
  const [told, setTold] = useState('nothing')
  return (
    <Page title="Tasks">
      <Text>{`Told: ${told}`}</Text>
      <Row cross="end">
        <TextField label="New task" value="" onChange={() => undefined} />
        <Button>Add</Button>
      </Row>
      <Table
        label="Tasks"
        columns={COLUMNS}
        rows={tasks.map(({ id, title, state, priority, person, due }) => ({ id, to: '/easel', cells: [title, { value: state }, { value: priority }, { value: person }, { day: due }] }))}
        onEdit={({ row, column, text }) => {
          setTold(`${row} ${column} ${text}`)
          setTasks(tasks.map((task) => (task.id === row ? { ...task, [column]: column === 'due' && text === '' ? null : text } : task)))
        }}
      />
    </Page>
  )
}
