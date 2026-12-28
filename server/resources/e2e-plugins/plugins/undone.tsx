import { useState } from 'react'
import { Button, Dialog, List, ListItem, Page, PeopleField, Popover, SidePanel, Stack, Surface, Text, TextField, Toast, type Person } from '@a-cloud/ui'

const WORDS = ['First', 'Second', 'Third']

export function Undone({ shape }: { shape: string }) {
  const [open, setOpen] = useState(false)
  const [gone, setGone] = useState<string[]>([])
  const close = () => setOpen(false)
  const words = (
    <List label="Comments">
      {WORDS.filter((word) => !gone.includes(word)).map((word) => (
        <ListItem key={word} title={word} actions={[{ id: 'delete', icon: 'trash', label: `Delete ${word}` }]} onAction={() => setGone([word])} />
      ))}
    </List>
  )
  return (
    <Page title="Undone">
      <Text>{`Kept: ${WORDS.length - gone.length}`}</Text>
      {shape === 'popover' ? <Popover label="Comments">{words}</Popover> : <Button onPress={() => setOpen(true)}>Comments</Button>}
      {open && shape === 'panel' ? <SidePanel label="Comments" onClose={close}>{words}</SidePanel> : null}
      <Dialog title="Comments" open={open && shape === 'dialog'} onClose={close}>{words}</Dialog>
      {gone.length > 0 ? <Toast message="Deleted." action="Undo" onAction={() => setGone([])} /> : null}
    </Page>
  )
}

export function Lines() {
  const [to, setTo] = useState<Person[]>([])
  const [name, setName] = useState('')
  return (
    <Page title="New message" fill>
      <Stack gap={0}>
        <PeopleField variant="line" label="To" value={to} onChange={setTo} />
        <TextField variant="line" label="Name" value={name} onChange={setName} />
      </Stack>
      <TextField variant="line" label="Subject" value={name} onChange={setName} />
      <Surface name="letter" label="Letter" height="fill" data={{ quiet: true }} />
    </Page>
  )
}
