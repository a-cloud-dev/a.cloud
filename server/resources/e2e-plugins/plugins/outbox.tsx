import { AppHeader, Button, DockWindow, NavAction, NavItem, NavSection, Page, PeopleField, RichText, Row, Stack, Surface, Text, TextField, Toast, ToggleChip, useState, type Doc, type Person } from '@a-cloud/ui'

export function Outbox({ opened }: { opened: boolean }) {
  const [written, setWritten] = useState(false)
  return (
    <Page title="Outbox" fill>
      <NavAction label="Write" onPress={() => setWritten(true)} />
      <NavSection title="Folders">
        <NavItem label="Inbox" icon="list" to="/outbox" count={7} strong />
        <NavItem label="Kept" icon="folder" to="/outbox/kept" count={90} />
      </NavSection>
      {opened ? <AppHeader title="Boat keys" back="Inbox" onBack={() => undefined} /> : null}
      {opened ? <Text>The keys hang in the office.</Text> : <Surface name="rows" label="Messages" height="fill" />}
      {written ? <Toast message="Moved to Kept" action="Undo" onAction={() => setWritten(false)} /> : null}
    </Page>
  )
}

export function Mailing() {
  const [to, setTo] = useState<Person[]>([])
  const [subject, setSubject] = useState('')
  const [quoted, setQuoted] = useState(false)
  const [text, setText] = useState<Doc | null>(null)
  return (
    <DockWindow title="New mail" onClose={() => undefined}>
      <Stack gap={2}>
        <Row gap={0}>
          <PeopleField variant="line" label="To" value={to} onChange={setTo} />
          <Button variant="text">Cc</Button>
          <Button variant="text">Bcc</Button>
        </Row>
        <TextField variant="line" label="Subject" value={subject} onChange={setSubject} />
      </Stack>
      <RichText label="Message" value={text} onChange={setText} />
      <ToggleChip label="Quoted text" pressed={quoted} onChange={setQuoted} />
      <Row gap={2}>
        <Button variant="filled">Send</Button>
        <Button>Discard</Button>
      </Row>
    </DockWindow>
  )
}
