import { Avatar, Button, Comment, Page, Reactions, RichText, Row, Stack, useState, type Doc } from '@a-cloud/ui'

const words = (text: string): Doc => ({ type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text }] }] })
const ACTIONS: NonNullable<Parameters<typeof Comment>[0]['actions']> = [
  { id: 'resolve', icon: 'check', label: 'Resolve' },
  { id: 'edit', icon: 'edit', label: 'Edit' },
  { id: 'delete', icon: 'trash', label: 'Delete', danger: true },
]
const LONG = 'The lamp at the end of the north quay has been out since Friday, and two pilots asked for a second one because the first cannot be seen from the west.'

export function Remarks() {
  const [told, setTold] = useState('Nothing yet')
  const [gone, setGone] = useState(false)
  const [text, setText] = useState<Doc | null>(null)
  const act = (who: string) => (action: string) => {
    setTold(`${who}: ${action}`)
    if (who === 'Pia' && action === 'delete') setGone(true)
  }
  return (
    <Page title="Remarks">
      <Row>
        <Avatar name="Anna Weber" />
        <RichText variant="field" tools="marked" label="Your comment" placeholder="Write a comment" value={text} onChange={setText} />
      </Row>
      <Stack gap={4}>
        <Comment author="Mira Holm" at="2026-12-24T08:00:00Z" edited quote="the north quay" marks={[{ kind: 'tag', label: 'Team only', icon: 'lock' }]} actions={ACTIONS} onAction={act('Mira')}>
          <RichText readOnly label="Comment" value={words(LONG)} />
          <Reactions given={[{ sign: '👍', count: 2 }]} onReact={() => undefined} />
          {gone ? null : (
            <Comment author="Pia Nordmann-Kleinschmidt" at="2026-12-25T08:00:00Z" current actions={ACTIONS} onAction={act('Pia')}>
              <RichText readOnly label="Comment" value={words('It is ordered.')} />
              <Comment author="Jonas Brandt" at="2026-12-26T08:00:00Z" actions={ACTIONS.slice(0, 1)} onAction={act('Jonas')}>
                <RichText readOnly label="Comment" value={words('And here on Monday.')} />
              </Comment>
            </Comment>
          )}
        </Comment>
        <Comment author="Lea" at="2026-12-27T08:00:00Z">
          <RichText readOnly label="Comment" value={words(told)} />
          <Button variant="outlined">Answer</Button>
        </Comment>
      </Stack>
    </Page>
  )
}
