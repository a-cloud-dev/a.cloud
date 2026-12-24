import { useEffect, useState } from 'react'
import { Button, definePlugin, DockWindow, FileBar, Page, Surface, Text, useShared, useSurface, useVisit } from '@a-cloud/ui'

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

type Written = { dirty: boolean; canUndo: boolean; canRedo: boolean; words: number }

const UNTOUCHED: Written = { dirty: false, canUndo: false, canRedo: false, words: 0 }

function Letter({ quiet }: { quiet: boolean }) {
  const editor = useSurface()
  const visit = useVisit()
  const [name, setName] = useState('Letter to Lea.docx')
  const [ruler, setRuler] = useState(false)
  const [state, setState] = useState(UNTOUCHED)
  const act = (id: string) => (id === 'ruler' ? setRuler(!ruler) : editor.send('run', id))
  return (
    <Page title={name}>
      <FileBar
        title={name}
        icon="document"
        back={{ label: 'All drawings' }}
        status={state.dirty ? { text: 'Saving', icon: 'refresh' } : { text: 'Saved', icon: 'accept' }}
        start={[
          { id: 'undo', label: 'Undo', icon: 'undo', keys: 'mod+z', disabled: !state.canUndo },
          { id: 'redo', label: 'Redo', icon: 'redo', keys: 'mod+shift+z', disabled: !state.canRedo },
        ]}
        end={[
          { id: 'print', label: 'Print', icon: 'print', keys: 'mod+p' },
          { id: 'comments', label: 'Comments', icon: 'comment', count: state.words },
          { id: 'share', label: 'Share', icon: 'share', main: true },
          { id: 'more', label: 'More for this letter', icon: 'more', items: [{ id: 'ruler', label: 'Ruler', checked: ruler }, { id: 'clear', label: 'Clear the letter', icon: 'trash', danger: true, separator: true }] },
        ]}
        search={{ placeholder: 'Search in this letter and everywhere', commands: [{ id: 'date', label: 'Insert the date', icon: 'calendar' }] }}
        onAction={act}
        onSearch={(text) => editor.send('find', text)}
        onRename={setName}
        onBack={() => (state.dirty ? editor.send('saveAndLeave') : visit('get', '/'))}
      />
      <Surface name="letter" label="Letter" surface={editor} height="fill" autoFocus data={{ quiet }} onMessage={({ type, data }) => (type === 'state' ? setState({ ...UNTOUCHED, ...Object(data) }) : type === 'left' ? visit('get', '/') : undefined)} />
    </Page>
  )
}

definePlugin({ views: { Easel, Whole, Timer, Letter }, windows: Tea })
