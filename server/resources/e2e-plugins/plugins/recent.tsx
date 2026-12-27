import { AppHeader, List, ListItem, Menu, NavAction, Page, Section, Text, useState } from '@a-cloud/ui'

const KINDS = ['Tide tables.docx', 'Harbour dues.xlsx', 'The new pier.pptx', 'North quay.jpg', 'Contract of the crane driver for the winter.pdf']
const RECENT = Array.from({ length: 120 }, (_, index) => ({ file: String(index + 1), name: KINDS[index % 5] ?? '' }))

export function Recent() {
  const [told, setTold] = useState('nothing')
  const onFile = ({ id, files }: { id: string; files: { name: string }[] }) => setTold(`${id}: ${files.map(({ name }) => name).join(', ')}`)
  const items = [
    { id: 'blank', label: 'Blank sheet', icon: 'plus' as const },
    { id: 'combine', label: 'Combine files', icon: 'combine' as const, file: { accept: '.pdf', multiple: true } },
    { id: 'recognise', label: 'Read a scan', icon: 'recognise' as const, file: {} },
  ]
  return (
    <Page title="Documents">
      <NavAction label="New" items={items} onChoose={setTold} onFile={onFile} />
      <AppHeader title="Documents">
        <Menu label="Bring" items={items} onChoose={setTold} onFile={onFile} />
      </AppHeader>
      <Text>{`Told ${told}`}</Text>
      <Section title="Recent">
        <List label="Recent" tiles>
          {RECENT.slice(0, 10).map(({ file, name }) => (
            <ListItem key={file} title={name} to={`/answered?file=${file}`} leading={[{ kind: 'preview', file, version: 'a1' }]} trailing={[{ kind: 'place', file }, { kind: 'text', text: 'Yesterday', tone: 'muted' }]} actions={[{ id: 'pin', icon: 'pin', label: 'Pin' }]} onAction={() => undefined} />
          ))}
        </List>
      </Section>
      <Section title="All">
        <List label="All">
          {RECENT.map(({ file, name }) => (
            <ListItem key={file} title={name} description="In Harbour" to={`/answered?file=${file}`} leading={[{ kind: 'preview', file: String(Number(file) + 1000), version: 'a1' }]} trailing={[{ kind: 'place', file: String(Number(file) + 1000) }, { kind: 'text', text: 'Yesterday', tone: 'muted' }]} />
          ))}
        </List>
      </Section>
    </Page>
  )
}
