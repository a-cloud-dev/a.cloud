import { useState } from 'react'
import { Button, definePlugin, Page, Surface, Text, useSurface } from '@a-cloud/ui'

type Props = { surface: string; sink: string; core: string }

function Easel({ surface, sink, core }: Props) {
  const handle = useSurface()
  const [heard, setHeard] = useState<string[]>([])
  return (
    <Page title="Easel">
      <Button onPress={() => handle.send('greet', { greeting: 'from the page' })}>Greet the surface</Button>
      <Button onPress={handle.focus}>Back to the drawing</Button>
      <Button
        onPress={() => {
          handle.focus()
          handle.send('tempt', {})
        }}
      >
        Tempt the drawing
      </Button>
      <Surface
        name={surface}
        label="Drawing"
        surface={handle}
        data={{ title: 'A letter', sink, core }}
        files={{ sample: 'sample' }}
        onMessage={({ type, data }) => setHeard((all) => [...all, `${type} ${JSON.stringify(data)}`])}
      />
      {heard.map((line, index) => (
        <Text key={index}>{line}</Text>
      ))}
    </Page>
  )
}

function Whole({ surface, sink, core }: Props) {
  return (
    <Page title="Whole drawing">
      <Surface name={surface} label="Drawing" height="fill" autoFocus data={{ title: 'A letter', sink, core }} files={{ sample: 'sample' }} />
    </Page>
  )
}

definePlugin({ views: { Easel, Whole } })
