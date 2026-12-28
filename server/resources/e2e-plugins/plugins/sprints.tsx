import { List, ListItem, Page, Section, Surface, Text, useState } from '@a-cloud/ui'

const SHORT = 'Sprint 3 · Payments and refunds, and everything that was left over from the sprint before it'

export function Sprints() {
  const [open, setOpen] = useState(false)
  const [told, setTold] = useState('nothing')
  return (
    <Page title="Sprints">
      <Section title="Next up" open={open} short={SHORT} onFold={setOpen} actions={[{ id: 'start', label: 'Start sprint' }]} onAction={setTold}>
        <List label="Tasks">
          <ListItem title="Refund a harbour due" />
        </List>
      </Section>
      <Section title="Later">
        <Text>{`Told: ${told}`}</Text>
      </Section>
      <Surface name="rows" label="One line" height={21} />
    </Page>
  )
}
