import { AppHeader, Avatar, Button, FileField, IconButton, Menu, Page, PeopleField, RichText, Row, Spacer, Stack, Surface, Tabs, Text, useFound, useState, type Doc, type Person } from '@a-cloud/ui'
import { answer } from './comment.tsx'

const TOOLS = ['archive', 'trash', 'bell', 'star', 'people', 'link', 'settings', 'comment'] as const
const words = (text: string): Doc => ({ type: 'paragraph', content: [{ type: 'text', text }] })
const heading = (text: string, level: number): Doc => ({ type: 'heading', attrs: { id: text.replace(' ', '-').toLowerCase(), level }, content: [{ type: 'text', text }] })
const LINES = Array.from({ length: 12 }, (_, at) => words(`Line ${at + 1} of what is known about the harbour and its berths.`))
const HARBOUR: Doc = { type: 'doc', content: [heading('Berths', 1), ...LINES, heading('North quay', 2), ...LINES, heading('Tides', 1), ...LINES, heading('Office', 1), ...LINES] }

const TOLD: Doc = {
  type: 'doc',
  content: [
    {
      type: 'expand',
      attrs: { open: false },
      content: [
        { type: 'expandTitle', content: [{ type: 'text', text: 'What the pilots asked, see the ' }, { type: 'text', text: 'crew list', marks: [{ type: 'link', attrs: { href: '/apps/easel/crew' } }] }] },
        words('They asked for a second lamp.'),
      ],
    },
    { type: 'expand', attrs: { open: true }, content: [{ type: 'expandTitle', content: [{ type: 'text', text: 'What was decided' }] }, words('The lamp is ordered.')] },
  ],
}

export function Folds() {
  const [told, setTold] = useState('nothing')
  return (
    <Page title="Minutes">
      <RichText readOnly label="Minutes" value={TOLD} onCheck={() => setTold('changed')} />
      <Text>{`Told: ${told}`}</Text>
    </Page>
  )
}

export function LongLetter() {
  const [answers, setAnswers] = useState(false)
  const [done, setDone] = useState('nothing')
  const [text, setText] = useState<Doc | null>(null)
  const [people, setPeople] = useState<Person[]>([])
  return (
    <Page title="A long letter">
      <Row stays gap={1}>
        {TOOLS.map((icon) => (
          <IconButton key={icon} icon={icon} label={`Do ${icon}`} onPress={() => setDone(icon)} />
        ))}
        <Menu icon="more" label="More" items={[{ id: 'print', label: 'Print' }]} onChoose={setDone} />
      </Row>
      <Text>{`Done: ${done}`}</Text>
      <RichText readOnly label="Letter" value={HARBOUR} />
      <Row>
        <Button onPress={() => setAnswers(true)}>Answer</Button>
      </Row>
      {answers ? (
        <Stack>
          <Row gap={0}>
            <PeopleField variant="line" label="To" value={people} onChange={setPeople} />
            <Button variant="text">Cc</Button>
            <Button variant="text">Bcc</Button>
          </Row>
          <RichText label="Your answer" value={text} autoFocus onChange={setText} />
          <Row>
            <Button variant="filled">Send</Button>
            <FileField label="" multiple onChange={(files) => setDone(files.map(({ name }) => name).join())} />
          </Row>
        </Stack>
      ) : null}
    </Page>
  )
}

export function Harbour({ readable }: { readable: boolean }) {
  return (
    <Page title="Harbour" width={readable ? 'readable' : 'full'}>
      <RichText readOnly label="Harbour" value={HARBOUR} contents="beside" />
    </Page>
  )
}

export function Comments() {
  const [text, setText] = useState<Doc | null>(null)
  const { found, onSearch } = useFound(answer)
  return (
    <Page title="Comments">
      <RichText variant="field" tools="marked" label="Comment" placeholder="Write a comment" value={text} onChange={setText} found={found} onSearch={onSearch} />
      <FileField label="" onChange={() => undefined} />
    </Page>
  )
}

export function Crew() {
  const [tab, setTab] = useState('talk')
  return (
    <Page title="Crew" fill>
      <AppHeader title="Harbour crew" tabs="beside" back="Chats" onBack={() => undefined}>
        <Avatar name="Lea Berg" />
        <Avatar name="Leon Falk" />
        <Tabs label="Views" items={[{ id: 'talk', label: 'Chat' }, { id: 'files', label: 'Files' }, { id: 'notes', label: 'Notes' }]} active={tab} onChange={setTab} />
        <Spacer />
        <IconButton icon="people" label="Members" count={4} onPress={() => undefined} />
        <IconButton icon="search" label="Search here" onPress={() => undefined} />
      </AppHeader>
      <Surface name="letter" label="Talk" height="fill" data={{}} />
    </Page>
  )
}

