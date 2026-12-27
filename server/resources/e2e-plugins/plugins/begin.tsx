import { List, ListItem, Page, Section, Text, useState } from '@a-cloud/ui'

const WAYS = [
  { id: 'document', name: 'Blank document', icon: 'document' as const },
  { id: 'files', name: 'From a.cloud', icon: 'folder' as const, signal: 'red' as const },
  { id: 'combine', name: 'Combine several files into one', icon: 'combine' as const, signal: 'green' as const },
]
const TEMPLATES = ['Letter', 'Report', 'Budget', 'Tracker', 'Pitch', 'Minutes', 'Invoice', 'Plan', 'Poster', 'Notes']

export function Begin() {
  const [told, setTold] = useState('nothing')
  const [all, setAll] = useState(false)
  return (
    <Page title="Begin">
      <Section title="New" actions={[{ id: 'all', label: all ? 'Fewer' : 'All templates' }]} onAction={() => setAll(!all)}>
        <List label="New" tiles={all ? true : 'row'}>
          {WAYS.map(({ id, name, icon, signal }) => (
            <ListItem key={id} title={name} leading={[{ kind: 'sign', icon, signal }]} onPress={() => setTold(id)} />
          ))}
          <ListItem title="From this device" leading={[{ kind: 'sign', icon: 'upload', signal: 'blue' }]} pick={{ accept: '.pdf' }} onPick={(files) => setTold(files.map(({ name }) => name).join())} />
          {TEMPLATES.map((name) => (
            <ListItem key={name} title={name} leading={[{ kind: 'picture', asset: name === 'Notes' ? 'gone.svg' : 'sheet.svg', whole: name === 'Pitch' }]} onPress={() => setTold(name)} />
          ))}
        </List>
      </Section>
      <Text>{`Told ${told}`}</Text>
      <List label="Ways">
        <ListItem title="From this device" leading={[{ kind: 'sign', icon: 'upload', signal: 'blue' }]} pick={{}} onPick={(files) => setTold(`row ${files.length}`)} />
        <ListItem title="Letter" leading={[{ kind: 'picture', asset: 'sheet.svg' }]} onPress={() => setTold('letter')} />
      </List>
    </Page>
  )
}
