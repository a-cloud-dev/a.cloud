import { Begin, BegunFiles, Button, definePlugin, FileLink, FilePicker, Form, List, ListItem, Menu, Page, Row, Text, TextField, useBegun, useForm, useState, useVisit } from '@a-cloud/ui'
import { post, type Letter } from './generated.ts'

function Letters({ letters = [] }: { letters?: Letter[] }) {
  return (
    <Page title="Letters">
      <Button to="/new" variant="filled">Write</Button>
      <List label="Letters" empty="No letters yet">
        {letters.map((letter) => <ListItem key={letter.id} title={letter.subject} to={`/${letter.id}`} />)}
      </List>
    </Page>
  )
}

function New() {
  const begun = useBegun('mail')
  const [files, setFiles] = useState(begun?.files ?? [])
  const form = useForm({ subject: begun?.title ?? '', recipient: begun?.people?.join(', ') ?? '', text: begun?.text ?? '' })
  return (
    <Page title="New letter">
      <Form error={form.error} onSubmit={() => form.post(post('/'), { files: files.map((file) => file.id) })}>
        <TextField label="Subject" {...form.field('subject')} />
        <TextField label="To" {...form.field('recipient')} />
        <TextField multiline label="Text" {...form.field('text')} />
        <BegunFiles files={files} onRemove={(id) => setFiles(files.filter((file) => file.id !== id))} />
        <Button type="submit" variant="filled" disabled={form.processing}>Send</Button>
      </Form>
    </Page>
  )
}

function One({ letter }: { letter?: Letter }) {
  const visit = useVisit()
  const [isPicking, setPicking] = useState(false)
  const [note, setNote] = useState('')
  if (!letter) return null
  const known = {
    title: letter.subject,
    text: letter.text,
    people: letter.recipient === '' ? undefined : [letter.recipient],
    about: { title: letter.subject, to: `/${letter.id}` },
    files: letter.node ? [{ node: Number(letter.node) }] : undefined,
  }
  return (
    <Page title={letter.subject} unsaved={note !== ''}>
      <Text>{letter.text}</Text>
      {letter.copy ? <FileLink label={letter.copy_name ?? 'File'} file="copy" /> : null}
      <Row wrap>
        <Begin what="event" with={known} />
        <Button to="/apps/planner/hasty?day=1">Plan quickly</Button>
        <Button to="/apps/planner/tidy">Tidy up</Button>
        <Button onPress={() => setPicking(true)}>Attach from Files</Button>
        <Menu label="More" items={[{ id: 'reply', label: 'Reply' }, { id: 'begin', separator: true, begin: { with: known } }]} />
      </Row>
      <TextField multiline label="Note" value={note} onChange={setNote} />
      <FilePicker label="Attach from Files" open={isPicking} onClose={() => setPicking(false)} onChoose={({ id }) => {
        setPicking(false)
        void visit('post', post(`/${letter.id}/file/${id}`))
      }} />
    </Page>
  )
}

definePlugin({ views: { Letters, New, One } })
