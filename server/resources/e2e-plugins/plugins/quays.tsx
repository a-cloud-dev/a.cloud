import { Button, Page, Section, Surface, Text, TextField, usePlace, useState, useVisit } from '@a-cloud/ui'

const BERTHS = Array.from({ length: 60 }, (_, at) => `Berth ${at + 1}`)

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
      <Surface name="pictures" label="Pictures" height={160} files={{ plan: 'plan', notes: 'sample' }} />
      {BERTHS.map((berth) => <Text key={berth}>{berth}</Text>)}
      <Section title="Lighthouse" place={last}>
        <Text>Lit at dusk</Text>
      </Section>
    </Page>
  )
}
