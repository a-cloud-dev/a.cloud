import { useEffect, useState } from 'react'
import { Button, definePlugin, DockWindow, Page, Surface, Text, useShared, useSurface } from '@a-cloud/ui'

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

type Running = { sink: string; core: string }

function Timer({ sink, core }: Props) {
  const [, setRunning] = useShared<Running | null>('running', null)
  return (
    <Page title="Timer">
      <Button onPress={() => setRunning({ sink, core })}>Start the tea timer</Button>
    </Page>
  )
}

function Seconds() {
  const [seconds, setSeconds] = useState(0)
  useEffect(() => {
    const ticking = setInterval(() => setSeconds((count) => count + 1), 1000)
    return () => clearInterval(ticking)
  }, [])
  return <Text>{`Steeping for ${seconds} s`}</Text>
}

function Tea() {
  const [running, setRunning] = useShared<Running | null>('running', null)
  if (!running) return null
  return (
    <DockWindow title="Tea timer" keep={{ to: '/timer' }} onClose={() => setRunning(null)}>
      <Seconds />
      <Surface name="editor" label="Notes on the tea" height={240} data={{ title: 'The tea', ...running }} files={{ sample: 'sample' }} />
    </DockWindow>
  )
}

definePlugin({ views: { Easel, Whole, Timer }, windows: Tea })
