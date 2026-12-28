import { AppHeader, Button, Dialog, List, ListItem, Menu, NavAction, NavItem, NavSection, Notice, Page, RichText, Row, Select, Tabs, TextField, ToggleChip, useState, type Doc } from '@a-cloud/ui'

const VIEWS = ['Übersicht', 'Backlog', 'Aktiver Sprint', 'Zeitleiste', 'Berichte', 'Komponenten', 'Freigaben', 'Einstellungen'].map((label, at) => ({ id: `v${at}`, label }))
const SORTS = [{ value: 'new', label: 'Newest first' }, { value: 'old', label: 'Oldest first' }]
const text = (words: string) => [{ type: 'text', text: words }]
const FOLDED: Doc = {
  type: 'doc',
  content: [
    { type: 'expand', attrs: { id: 'e1', open: true }, content: [{ type: 'expandTitle', content: text('Contents') }, { type: 'toc', attrs: { items: [{ id: 'h1', text: 'Berths', level: 1 }] } }] },
    { type: 'heading', attrs: { id: 'h1', level: 1 }, content: text('Berths') },
    { type: 'paragraph', content: text('Three of them.') },
  ],
}

export function Small({ opened }: { opened: boolean }) {
  const [tab, setTab] = useState('v6')
  const [sort, setSort] = useState('new')
  const [unread, setUnread] = useState(false)
  const [asking, setAsking] = useState(false)
  const [ringing, setRinging] = useState(false)
  return (
    <Page title="Small things" nav="strip">
      <NavAction label="Write" onPress={() => setUnread(true)} />
      <NavSection title="Talks">
      <NavItem label="Talks" icon="comment" to="/small" count={3} strong />
      <NavItem label="Calls" icon="phone" to="/small/calls" count={4} strong />
      <NavItem label="Files" icon="folder" to="/small/files" count={90} />
      </NavSection>
      {opened ? <AppHeader title="One talk" back="Talks" onBack={() => undefined} /> : null}
      <Tabs label="Views" items={VIEWS} active={tab} onChange={setTab} />
      <Row wrap>
        <ToggleChip label="Unread" pressed={unread} onChange={setUnread} />
        <Select label="Order" compact value={sort} options={SORTS} onChange={setSort} />
        <Select label="Order found by words" compact search value={sort} options={SORTS} onChange={setSort} />
        <Menu label="More filters" items={[{ id: 'a', label: 'With files' }]} />
        <Button onPress={() => setAsking(true)}>Rename</Button>
        <Button onPress={() => setRinging(true)}>Ring</Button>
      </Row>
      <RichText readOnly label="Page" value={FOLDED} />
      <List label="Letters">
        {Array.from({ length: 40 }, (_, at) => (
          <ListItem key={at} title={`Letter ${at + 1}`} to={`/small/${at}`} />
        ))}
      </List>
      {ringing ? <Notice title="Mira Sand" text="is calling" actions={[{ id: 'take', label: 'Answer', tone: 'primary' }]} onAction={() => setRinging(false)} /> : null}
      <Dialog open={asking} title="Rename" confirm={{ label: 'Save' }} onConfirm={() => setAsking(false)} onClose={() => setAsking(false)}>
        <TextField label="Name" value="Harbour" onChange={() => undefined} />
        <List label="Names before">
          <ListItem title="Quay" onPress={() => setAsking(false)} />
        </List>
      </Dialog>
    </Page>
  )
}
