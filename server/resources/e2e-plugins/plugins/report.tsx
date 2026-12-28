import { Attachments, Button, Dialog, DropArea, FileField, Form, Page, RichText, Stack, Text, TextField, useState, type Doc } from '@a-cloud/ui'

const FILES = [{ id: '1', name: 'Berth plan.pdf', size: 1_240_000, file: 'plan' }]
const namesOf = (files: { name: string }[]) => files.map(({ name }) => name).join()

export function Report({ bare }: { bare: boolean }) {
  const [told, setTold] = useState<string[]>([])
  const [asking, setAsking] = useState(false)
  const [title, setTitle] = useState('')
  const [text, setText] = useState<Doc | null>(null)
  const tell = (what: string) => setTold((before) => [...before, what])
  return (
    <Page title="Faults">
      <Text>{`Told: ${told.join(' | ')}`}</Text>
      {bare ? null : <DropArea label="Bring files" accept="image/*" onDrop={(files) => tell(`area ${namesOf(files)}`)} />}
      <Button onPress={() => setAsking(true)}>Report a fault</Button>
      <TextField label="Search the faults" value={title} onChange={setTitle} />
      <RichText label="Notes" value={text} onChange={setText} onUpload={({ name }) => tell(`text ${name}`)} />
      {asking ? (
        <Dialog open title="A fault" onClose={() => setAsking(false)}>
          <Form label="Fault">
            <TextField label="What is wrong" value={title} onChange={setTitle} />
            {bare ? null : <FileField label="Pictures" accept="image/*" multiple onChange={(files) => tell(`field ${namesOf(files)}`)} />}
            <Attachments label="Attached so far" as="rows" files={FILES} />
          </Form>
        </Dialog>
      ) : null}
      <Stack gap={2}>
        <Text>Below</Text>
      </Stack>
    </Page>
  )
}
