import { AppHeader, Button, Dialog, List, ListItem, Page, Table, Text, TextField, useState } from '@a-cloud/ui'

const LONG = `https://example.com/${'path/'.repeat(500)}`

function Mail() {
  return (
    <List label="Mail">
      <ListItem title={`Subject ${'very '.repeat(120)}long`} description="From the harbour master" trailing={[{ kind: 'text', text: 'The plan', to: LONG }]} />
      <ListItem title="Tides" />
    </List>
  )
}

function Ships() {
  return <Table label="Ships" columns={[{ key: 'name', title: 'Name' }]} rows={Array.from({ length: 2100 }, (_, at) => ({ id: String(at), cells: [`Ship ${at + 1}`] }))} />
}

export function Outside({ shape }: { shape: string }) {
  const [text, setText] = useState('')
  const [sent, setSent] = useState('')
  const [asking, setAsking] = useState(false)
  return (
    <Page title="Post" fill={shape === 'crowded' || shape === 'inside'} onSettings={() => setAsking(true)}>
      <Dialog title="Post settings" open={asking} onClose={() => setAsking(false)}>
        <Text>How long a mail is kept</Text>
      </Dialog>
      {shape === 'crowded' ? (
        <AppHeader title="Post">
          <Button onPress={() => setSent('x')}>Answer</Button>
          <Button onPress={() => setSent('x')}>Forward</Button>
        </AppHeader>
      ) : null}
      {shape === 'inside' ? <AppHeader title="One mail" back="All mail" onBack={() => setSent('')} /> : null}
      {shape === 'mail' ? <Mail /> : null}
      {shape === 'ships' ? <Ships /> : null}
      {shape === 'typing' ? (
        <>
          <TextField label="Note" value={text} onChange={setText} />
          <Button onPress={() => setSent(text)}>Send</Button>
          <Text>{`Heard ${text.length}, sent ${sent.length}`}</Text>
        </>
      ) : null}
    </Page>
  )
}
