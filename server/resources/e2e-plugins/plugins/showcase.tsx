import { useState } from 'react'
import { Board, Button, Checkbox, definePlugin, Dialog, FileField, FileLink, Form, Hotkey, Image, List, ListItem, Page, Popover, Section, Select, TextField, useCall, useForm, useRemember, useVisit, WhenVisible } from '@a-cloud/ui'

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

definePlugin({ views: { Board: BoardView, Editor, Parts } })
