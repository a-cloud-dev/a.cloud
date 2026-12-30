import { useEffect, useState } from 'react'
import { AppHeader, Button, Checkbox, definePlugin, Dialog, DockWindow, FileBar, IconButton, List, ListItem, NavItem, NavSection, Page, Ribbon, Row, Spacer, StatusChip, Surface, Tag, Text, TextField, useShared, useSurface, useVisit } from '@a-cloud/ui'
import { Shared } from './access.tsx'
import { Answered } from './reactions.tsx'
import { Attached } from './attached.tsx'
import { Begin } from './begin.tsx'
import { Outside } from './outside.tsx'
import { Outbox } from './outbox.tsx'
import { Comments, Crew, Folds, Harbour, LongLetter } from './reading.tsx'
import { Grows } from './grows.tsx'
import { Leafed } from './leafed.tsx'
import { Labels } from './labels.tsx'
import { Remarks } from './remarks.tsx'
import { Report } from './report.tsx'
import { Epics } from './epics.tsx'
import { Sprints } from './sprints.tsx'
import { Recent } from './recent.tsx'
import { Register } from './register.tsx'
import { Small } from './small.tsx'
import { Staying } from './staying.tsx'
import { Both, Chosen, Resting } from './chosenRows.tsx'
import { Assignee } from './assignee.tsx'
import { Backlog } from './backlog.tsx'
import { Comment } from './comment.tsx'
import { Tasks } from './tasks.tsx'
import { Lines, Undone } from './undone.tsx'
import { Quays } from './quays.tsx'
import { When } from './when.tsx'
import { Letters, Write } from './writing.tsx'

type Props = { surface: string; sink: string; core: string }

function Easel({ surface, sink, core }: Props) {
  const handle = useSurface()
  const other = useSurface()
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
      <Button onPress={() => handle.send('ask', {})}>Ask in the drawing</Button>
      <Surface
        name={surface}
        label="Drawing"
        surface={handle}
        data={{ title: 'A letter', sink, core }}
        files={{ sample: 'sample' }}
        onMessage={({ type, data }) => {
          if (type === 'other') return other.send('ask', {})
          if (type === 'echo') return handle.send('ask', {})
          setHeard((all) => [...all, `${type} ${JSON.stringify(data)}`])
        }}
      />
      {surface === 'asking' ? <Surface name={surface} label="Other drawing" surface={other} data={{ title: 'Another letter', sink, core }} /> : null}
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

type Running = { surface: string; sink: string; core: string }

function Timer({ surface, sink, core }: Props) {
  const [, setRunning] = useShared<Running | null>('running', null)
  return (
    <Page title="Timer">
      <Button onPress={() => setRunning({ surface, sink, core })}>Start the tea timer</Button>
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
      <Surface name={running.surface} label="Notes on the tea" height={240} data={{ title: 'The tea', sink: running.sink, core: running.core }} files={{ sample: 'sample' }} />
    </DockWindow>
  )
}

function Windows() {
  return (
    <>
      <Tea />
      <Letters />
    </>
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
        search={{ placeholder: 'Search in this letter and everywhere', commands: [{ id: 'date', label: 'Insert the date', icon: 'calendar' }, { id: 'name', label: 'Insert a name', icon: 'edit' }] }}
        onAction={act}
        onSearch={(text) => editor.send('find', text)}
        onRename={setName}
        onBack={() => (state.dirty ? editor.send('saveAndLeave') : visit('get', '/'))}
      />
      <Surface name="letter" label="Letter" surface={editor} height="fill" autoFocus data={{ quiet }} onMessage={({ type, data }) => (type === 'state' ? setState({ ...UNTOUCHED, ...Object(data) }) : type === 'left' ? visit('get', '/') : undefined)} />
    </Page>
  )
}

const STYLES = [
  { value: 'text', label: 'Plain text' },
  { value: 'heading', label: 'Heading' },
]

function Styles() {
  const editor = useSurface()
  const [style, setStyle] = useState('text')
  return (
    <Page title="Styles">
      <Ribbon
        label="Tools"
        tabs={[{ id: 'start', label: 'Start', groups: [{ id: 'styles', label: 'Styles', icon: 'document', shrink: 1, controls: [{ kind: 'select', id: 'style', label: 'Style', options: STYLES }] }] }]}
        values={{ style: { value: style } }}
        onCommand={({ value }) => {
          setStyle(value ?? 'text')
          editor.focus()
        }}
      />
      <Surface name="letter" label="Letter" surface={editor} height="fill" autoFocus data={{ quiet: true }} />
    </Page>
  )
}

function Sheet() {
  return (
    <Page title="Sheet">
      <TextField label="Name" value="" onChange={() => undefined} />
      <Surface name="sheet" label="Sheet" height={400} />
    </Page>
  )
}

const YEARS = [2026, 2027]

function Year({ year }: { year: number }) {
  const visit = useVisit()
  const [tides, setTides] = useState(true)
  const [asking, setAsking] = useState(false)
  return (
    <Page title={`Tides of ${year}`} fill settings="/" onSettings={() => setAsking(true)}>
      <AppHeader title={`Tides of ${year}`}>
        <Button onPress={() => void visit('get', '/year/2026')}>This year</Button>
        <Spacer />
        <Button variant="filled" onPress={() => setTides(true)}>Show the tides</Button>
      </AppHeader>
      <NavSection title="Years">
        {YEARS.map((one) => (
          <NavItem key={one} label={String(one)} icon="calendar" to={`/year/${one}`} active={one === year} onPress={() => void visit('get', `/year/${one}`)} />
        ))}
      </NavSection>
      <NavSection title="Shown">
        <NavItem label="Tides" colour="#4f5bd5" pressed={tides} onPress={() => setTides(!tides)} />
      </NavSection>
      <Surface name="letter" label="Letter" height="fill" data={{ quiet: true }} />
      <Dialog title="Settings of the tides" open={asking} onClose={() => setAsking(false)}>
        <Text>{`Tides are ${tides ? 'shown' : 'hidden'}`}</Text>
      </Dialog>
    </Page>
  )
}

function Looks() {
  const [filled, setFilled] = useState(true)
  return (
    <Page title="Looks">
      <Row>
        <Button>Outlined</Button>
        <Button variant="filled">Filled</Button>
        <Button variant="text">Text</Button>
        <Button variant="quiet">Quiet</Button>
        <Button variant="danger">Danger</Button>
        <Button disabled>Off</Button>
        <Button variant="filled" disabled>Filled off</Button>
        <IconButton icon="star" label="Star" />
        <IconButton icon="pin" label="Pinned" pressed />
      </Row>
      <Row>
        <Tag label="Tag" />
        <StatusChip label="Tinted" signal="green" tinted />
        <Checkbox label="Checked" checked={filled} onChange={setFilled} />
        <Checkbox label="Empty" checked={false} onChange={() => undefined} />
      </Row>
      <TextField label="Field" value="Written" onChange={() => undefined} />
      <List label="Rows">
        <ListItem title="First row" onPress={() => undefined} />
        <ListItem title="Chosen row" selected onPress={() => undefined} />
      </List>
      <Surface name="looks" label="Drawing" height={260} />
    </Page>
  )
}

definePlugin({ views: { Attached, Easel, Assignee, Backlog, Whole, Looks, Chosen, Resting, Undone, Lines, Tasks, Comment, Both, Shared, Answered, Begin, Recent, Register, Remarks, Sprints, Grows, Leafed, Labels, Quays, When, Report, Epics, Small, Comments, Crew, Folds, Harbour, LongLetter, Outbox, Staying, Timer, Letter, Styles, Sheet, Outside, Write, Year }, windows: Windows })
