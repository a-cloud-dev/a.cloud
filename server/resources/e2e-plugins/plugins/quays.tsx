import { Button, List, ListItem, Page, Section, Surface, Text, TextField, usePlace, useState, useVisit } from '@a-cloud/ui'

const BERTHS = Array.from({ length: 60 }, (_, at) => `Berth ${at + 1}`)

const TASKS = [{ id: '1', title: 'Repair the crane', below: false }, { id: '2', title: 'Order the rope', below: true }]

function Tasks() {
  const [tasks, setTasks] = useState(TASKS)
  const change = (id: string, next: object) => setTasks(tasks.map((task) => (task.id === id ? { ...task, ...next } : task)))
  return (
    <List label="Tasks">
      {tasks.map(({ id, title, below }, at) => (
        <ListItem key={id} id={id} title={title} indent={below} onRename={(words) => change(id, { title: words })} onIndent={at === 0 ? undefined : (into) => change(id, { below: into })} />
      ))}
    </List>
  )
}

export function Quays() {
  const visit = useVisit()
  const last = usePlace()
  const [told, setTold] = useState('nothing yet')
  const [key, setKey] = useState('')
  return (
    <Page title="Quays" unsaved={key !== ''}>
      <Button onPress={last.show}>Show the lighthouse</Button>
      <Button onPress={() => void visit('get', '/labels', undefined, { asks: true }).then((errors) => setTold(errors.visit ?? 'gone'))}>To the labels</Button>
      <Button onPress={() => void visit('get', '/quays', undefined, { download: 'plan' }).then((errors) => setTold(errors.download ?? 'plan saved'))}>Save the plan</Button>
      <Text>{`Told: ${told}`}</Text>
      <TextField label="Key of the gate" secret value={key} onChange={setKey} />
      <Tasks />
      <Surface name="pictures" label="Pictures" height={160} files={{ plan: 'plan', notes: 'sample' }} />
      {BERTHS.map((berth) => <Text key={berth}>{berth}</Text>)}
      <Section title="Lighthouse" place={last}>
        <Text>Lit at dusk</Text>
      </Section>
    </Page>
  )
}
