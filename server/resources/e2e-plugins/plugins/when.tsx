import { Button, Hotkey, MomentPicker, Page, Row, Text, useState } from '@a-cloud/ui'

const at = (day: number, hour: number) => new Date(2027, 0, day, hour).toISOString()

const CHOICES = [
  { label: 'Yesterday evening', at: at(4, 18) },
  { label: 'In 20 minutes', in: 20 },
  { label: 'Tomorrow morning', at: at(6, 8) },
  { label: 'In ten days', at: at(15, 13) },
]

export function When() {
  const [told, setTold] = useState('nothing')
  const [open, setOpen] = useState(false)
  const snooze = (moment: string) => {
    setOpen(false)
    setTold(`back ${moment}`)
  }
  return (
    <Page title="When" width="readable">
      <Row gap={2}>
        <MomentPicker label="Send later" icon="clock" choices={CHOICES} clock="24" onChoose={(moment) => setTold(`send ${moment}`)} />
        <MomentPicker label="Remind me" onChoose={(moment) => setTold(`remind ${moment}`)} />
        <Button onPress={() => setOpen(true)}>Come back</Button>
      </Row>
      <Hotkey keys="b" label="Come back" onPress={() => setOpen(true)} />
      <MomentPicker label="Snooze" open={open} choices={CHOICES} clock="24" onChoose={snooze} onClose={() => setOpen(false)} />
      <Text>{`Told: ${told}`}</Text>
    </Page>
  )
}
