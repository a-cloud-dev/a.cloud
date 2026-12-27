import { Button, List, ListItem, Page, Table, Text, TextField, useState } from '@a-cloud/ui'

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
  return (
    <Page title="Post">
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
