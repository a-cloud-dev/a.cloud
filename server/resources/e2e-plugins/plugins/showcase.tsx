import { useState } from 'react'
import { TitleField, Table, SearchField, AppHeader, Board, Button, Checkbox, definePlugin, Dialog, DockWindow, FileField, FileLink, Form, Hotkey, Image, List, ListItem, MultiSelectField, NavAction, Notice, Page, PeopleField, Popover, Properties, Property, RichText, Section, Select, Text, TextField, useCall, useEditor, useForm, useRemember, useShared, useVisit, WhenVisible, type Doc, type Person } from '@a-cloud/ui'

type Card = { id: string; column: string; title: string; meta?: string }
type Column = { id: string; title: string }

function BoardView({ columns, cards }: { columns: Column[]; cards: Card[] }) {
  const visit = useVisit()
  const [moves, setMoves] = useState(0)
  return (
    <Page title="Board" lead={`${moves} moves`}>
      <Board
        label="Sprint"
        columns={columns}
        cards={cards}
        onMove={(move) => {
          setMoves((count) => count + 1)
          void visit('post', '/board/move', move)
        }}
      />
    </Page>
  )
}

function Editor({ note }: { note: { id: number; title: string; body: string; kind: string; done: boolean } }) {
  const [open, setOpen] = useState(false)
  const form = useForm({ title: note.title, body: note.body, kind: note.kind, done: note.done })
  return (
    <Page title={note.title}>
      <Form label="Edit note" onSubmit={() => form.post(`/${note.id}`)}>
        <TextField label="Title" {...form.field('title')} />
        <TextField label="Text" multiline {...form.field('body')} />
        <Select label="Kind" options={[{ value: 'idea', label: 'Idea' }, { value: 'task', label: 'Task' }]} value={form.data.kind} onChange={(kind) => form.setData({ kind })} />
        <Checkbox label="Done" checked={form.data.done} onChange={(done) => form.setData({ done })} />
        <Button type="submit" variant="filled">Save</Button>
      </Form>
      <Section title="Danger">
        <Button variant="danger" onPress={() => setOpen(true)}>Delete</Button>
      </Section>
      <List label="Navigation">
        <ListItem title="Open the board" to="/board" />
      </List>
      <Dialog title="Delete this note?" open={open} onClose={() => setOpen(false)}>
        <Button onPress={() => setOpen(false)}>Keep it</Button>
      </Dialog>
    </Page>
  )
}

function Parts({ comments, received }: { comments?: string[]; received: string[] }) {
  const call = useCall()
  const visit = useVisit()
  const [count, setCount] = useRemember(0, 'count')
  const [total, setTotal] = useState('not asked')
  const [files, setFiles] = useState<string[]>([])
  const bump = () => setCount(count + 1)
  return (
    <Page title="Parts" lead={`${count} counted`}>
      <Hotkey keys="b" label="Count one more" onPress={bump} />
      <Button onPress={bump}>Count</Button>
      <Button onPress={() => void call('get', '/parts/total').then(({ data }) => setTotal(String(data)))}>Ask for the total</Button>
      <List label="Total">
        <ListItem title={total} />
      </List>
      <Popover label="Details">
        <Checkbox label="Inside the popover" checked onChange={() => undefined} />
      </Popover>
      <FileField label="Pictures" accept="image/*" multiple onChange={(picked) => setFiles(picked.map((file) => file.id))} />
      <Button variant="filled" disabled={files.length === 0} onPress={() => void visit('post', '/parts/files', {}, { files, background: true })}>
        Attach
      </Button>
      {received.map((key) => (
        <Section key={key} title={key}>
          <Image file={key} alt={`Picture ${key}`} />
          <FileLink file={key} label={`Download ${key}`} />
        </Section>
      ))}
      <List label="Filler">
        {Array.from({ length: 30 }, (_, index) => (
          <ListItem key={index} title={`Row ${index + 1}`} />
        ))}
      </List>
      <WhenVisible onVisible={() => void visit('get', '/parts', undefined, { only: ['comments'], background: true })}>
        <List label="Comments" empty="Loading comments">
          {(comments ?? []).map((comment) => (
            <ListItem key={comment} title={comment} />
          ))}
        </List>
      </WhenVisible>
    </Page>
  )
}

type Letter = { id: number; from: string; subject: string }

function Inbox({ query, letters }: { query: string; letters: Letter[] }) {
  const visit = useVisit()
  const [, setWriting] = useShared('writing', false)
  const [filtering, setFiltering] = useState(false)
  const [typed, setTyped] = useState('')
  return (
    <Page
      title={query ? `Found for ${query}` : 'Inbox'}
      lead={typed ? `Heard ${typed}` : undefined}
      search={{ placeholder: 'Search letters', value: query, filter: 'Filter letters', commands: [{ id: 'write', label: 'Write a letter', icon: 'edit', keys: 'c' }] }}
      onSearch={(text) => void visit('get', '/inbox', text ? { q: text } : {})}
      onSearchChange={setTyped}
      onFilter={() => setFiltering(true)}
      onCommand={() => setWriting(true)}
    >
      <NavAction label="Write a letter" icon="edit" onPress={() => setWriting(true)} />
      <List label="Letters">
        {letters.map((letter) => (
          <ListItem key={letter.id} title={letter.from} description={letter.subject} />
        ))}
      </List>
      <Dialog title="Filter letters" open={filtering} onClose={() => setFiltering(false)}>
        <Text>From, to and date</Text>
      </Dialog>
    </Page>
  )
}

function Writing() {
  const [writing, setWriting] = useShared('writing', false)
  const [to, setTo] = useState<Person[]>([])
  const [subject, setSubject] = useState('')
  const [text, setText] = useState('')
  if (!writing) return null
  return (
    <DockWindow title="New letter" onClose={() => setWriting(false)}>
      <PeopleField variant="line" label="To" value={to} onChange={setTo} autoFocus />
      <TextField variant="line" label="Subject" value={subject} onChange={setSubject} />
      <TextField label="Text" multiline value={text} onChange={setText} />
    </DockWindow>
  )
}

const wordsOf = (value: Doc | null) => JSON.stringify(value).match(/"text":"[^"]*"/g)?.join(' ') ?? 'nothing'

function Draft({ draft }: { draft: { text: Doc | null; saves: number } }) {
  const visit = useVisit()
  const editor = useEditor()
  const [published, setPublished] = useState('')
  const publish = async () => {
    const { stored, value } = await editor.flush()
    setPublished(stored ? wordsOf(value) : 'not stored')
  }
  return (
    <Page title="Draft" lead={`Kept ${draft.saves} times: ${wordsOf(draft.text)}`}>
      <RichText editor={editor} label="Text" value={draft.text} session={{ kind: 'draft', id: '1' }} onChange={(text) => void visit('post', '/draft', { text })} />
      <Button onPress={() => void publish()}>Publish</Button>
      <Text>{`Published ${published}`}</Text>
      <List>
        <ListItem title="To the answer" to="/answer" />
      </List>
    </Page>
  )
}

function Answer({ answers }: { answers: string[] }) {
  const visit = useVisit()
  const [text, setText] = useState('')
  const send = () => void visit('post', '/answer', { text }).then(() => setText(''))
  return (
    <Page title="Answer" lead={`Sent ${answers.join(', ')}`} unsaved={text !== ''}>
      <TextField label="Your answer" multiline value={text} onChange={setText} />
      <Button onPress={send}>Send</Button>
    </Page>
  )
}

function Talk({ open, names }: { open: string; names: string[] }) {
  const visit = useVisit()
  const [calling, setCalling] = useState(false)
  const [, setWriting] = useShared('writing', false)
  return (
    <Page title="Talks">
      {open === 'none' ? null : <AppHeader title={open} back="Talks" onBack={() => void visit('get', '/talk/none')} />}
      <List label="Conversations">
        {names.map((name) => (
          <ListItem key={name} title={name} onPress={() => void visit('get', `/talk/${name}`)} />
        ))}
      </List>
      <Text>{`Open: ${open}`}</Text>
      <Button onPress={() => setWriting(true)}>Write</Button>
      <Button onPress={() => void setTimeout(() => setCalling(true), 300)}>Wait for a call</Button>
      {calling ? <Notice title="Mira Sand" text="is calling" actions={[{ id: 'take', label: 'Answer', tone: 'primary' }]} onAction={() => setCalling(false)} /> : null}
    </Page>
  )
}

function Long({ size, text }: { size: string; text: Doc | null }) {
  const visit = useVisit()
  const [state, setState] = useState('Unchanged')
  const save = (next: Doc | null) => void visit('post', `/long/${size}`, { text: next }).then((errors) => setState(errors['text'] ?? `Saved ${JSON.stringify(next).length}`))
  return (
    <Page title="Long text">
      <Text>{state}</Text>
      <RichText label="Text" value={text} onChange={save} />
    </Page>
  )
}

type Kept = { name: string; note: string; heading: string; find: string; points: string; cell: string; ready: boolean; text: Doc | null }

function Echo({ kept }: { kept: Kept }) {
  const visit = useVisit()
  const save = (changes: Partial<Kept>) => void visit('post', '/echo', changes)
  return (
    <Page title="Kept by the server">
      <TitleField label="Heading" value={kept.heading} onChange={(heading) => save({ heading })} />
      <Properties>
        <Property label="Tags">
          <MultiSelectField label="Tags" values={[kept.heading]} options={[{ value: kept.heading, label: kept.heading }]} onChange={() => undefined} />
        </Property>
      </Properties>
      <TextField label="Name" value={kept.name} onChange={(name) => save({ name })} />
      <TextField label="Note" multiline value={kept.note} onChange={(note) => save({ note })} />
      <TextField label="Points" value={kept.points} onCommit={(points) => save({ points })} />
      <SearchField label="Find" value={kept.find} onSubmit={(find) => save({ find })} />
      <Checkbox label="Ready" checked={kept.ready} onChange={(ready) => save({ ready })} />
      <Table label="Berths" columns={[{ key: 'berth', title: 'Berth' }, { key: 'guest', title: 'Guest' }]} rows={[{ id: 'a', cells: ['North', { edit: true, text: kept.cell }] }]} onEdit={({ text }) => save({ cell: text })} />
      <RichText label="Text" value={kept.text} onChange={(text) => save({ text })} />
      <Text>{`Server: ${JSON.stringify(kept)}`}</Text>
    </Page>
  )
}

definePlugin({ views: { Talk, Long, Echo, Answer, Board: BoardView, Draft, Editor, Inbox, Parts }, windows: Writing })
