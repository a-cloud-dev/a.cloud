import { Button, Dialog, DockWindow, FileField, Hotkey, IconButton, Menu, Page, RichText, Row, Spacer, Stack, Text, TextField, useShared, useState, type Doc } from '@a-cloud/ui'
import { Mailing } from './outbox.tsx'

const LATER = [{ id: 'morning', label: 'Tomorrow morning' }, { id: 'monday', label: 'On Monday' }]
const LINES = 200

const linesOf = (count: number): Doc => ({ type: 'doc', content: Array.from({ length: count }, (_, at) => ({ type: 'paragraph', content: [{ type: 'text', text: `Line ${at + 1}` }] })) })

export function Write({ shape }: { shape: string }) {
  const [, open] = useShared<string | null>('writing', null)
  return (
    <Page title="Post">
      <Button onPress={() => open(shape)}>New letter</Button>
    </Page>
  )
}

export function Letters() {
  const [shape, setShape] = useShared<string | null>('writing', null)
  if (shape === 'mail') return <Mailing />
  return shape === null ? null : <Letter shape={shape} onClose={() => setShape(null)} />
}

function Letter({ shape, onClose }: { shape: string; onClose: () => void }) {
  const [to, setTo] = useState('')
  const [subject, setSubject] = useState('')
  const [text, setText] = useState<Doc | null>(shape === 'long' ? linesOf(LINES) : null)
  const [done, setDone] = useState('')
  return (
    <DockWindow title="New letter" onClose={onClose}>
      <Stack gap={2}>
        <TextField variant="line" label="To" value={to} onChange={setTo} />
        <TextField variant="line" label="Subject" value={subject} onChange={setSubject} />
      </Stack>
      <RichText label="Message" variant={shape === 'field' ? 'field' : undefined} tools={shape === 'below' ? 'below' : undefined} value={text} onChange={setText} />
      <Row gap={2}>
        <Button variant="filled" onPress={() => setDone('Sent')}>Send</Button>
        <Menu label="Send later" icon="clock" items={LATER} onChoose={setDone} />
        <FileField label="Attach files" multiple onChange={(files) => setDone(`Attached ${files.length}`)} />
        <IconButton icon="star" label="Star" onPress={() => setDone('Starred')} />
        <Spacer />
        <IconButton icon="trash" label="Discard" onPress={onClose} />
      </Row>
      <Text tone="muted" size="small">{done}</Text>
      <Hotkey keys="mod+enter" label="Send" onPress={() => setDone('Sent')} />
      <Dialog title="Send without a subject?" open={false} onClose={() => undefined}>
        <Text>Nothing stands in the subject.</Text>
      </Dialog>
    </DockWindow>
  )
}
