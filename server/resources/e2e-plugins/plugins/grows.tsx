import { Button, Page, Row, Surface, Text, useState } from '@a-cloud/ui'

export function Grows() {
  const [lines, setLines] = useState(3)
  return (
    <Page title="Berths" width="readable">
      <Row gap={2}>
        <Button onPress={() => setLines(30)}>Thirty lines</Button>
        <Button onPress={() => setLines(1)}>One line</Button>
      </Row>
      <Surface name="grows" label="Berths" height="content" most={600} data={{ lines }} />
      <Text>Below the berths</Text>
    </Page>
  )
}
