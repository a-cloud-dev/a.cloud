import { Attachments, Button, Page, Row, Text, ToggleChip, useState, useVisit } from '@a-cloud/ui'

const FILES = [
  { id: '1', name: 'Quay in the morning.png', size: 48_200, picture: 'quay-small', file: 'quay' },
  { id: '2', name: 'Berth plan for April, second version.pdf', size: 1_240_000, type: 'application/pdf', file: 'plan', note: 'Pia Nord' },
  { id: '3', name: 'Crane.png', size: 96_000, picture: 'crane-small', file: 'crane' },
  { id: '4', name: 'Tides.xlsx', size: 18_000, file: 'tides' },
]
const MENU = [{ id: 'keep', label: 'Save to Files', icon: 'folder' as const }]

export function Attached({ plain, late }: { plain: boolean; late: boolean }) {
  const [files, setFiles] = useState(FILES)
  const [rows, setRows] = useState(false)
  const visit = useVisit()
  const [told, setTold] = useState('Nothing yet')
  const [large, setLarge] = useState<string>()
  const open = (id: string) => {
    setTold(`Opened ${id}`)
    if (late) void visit('get', '/attached')
  }
  return (
    <Page title="Berth plan">
      <Row gap={2}>
        <ToggleChip label="As rows" pressed={rows} onChange={setRows} />
        <Text tone="muted">{told}</Text>
        <Button onPress={() => setLarge('3')}>See the crane</Button>
      </Row>
      <Attachments
        label="Attached files"
        files={files}
        open={large}
        onClose={() => {
          setLarge(undefined)
          setTold('Closed')
        }}
        as={rows ? 'rows' : 'tiles'}
        menu={plain ? undefined : MENU}
        onOpen={plain ? undefined : open}
        onChoose={plain ? undefined : ({ id, file }) => setTold(`${id} ${file}`)}
        onRemove={(id) => setFiles(files.filter((file) => file.id !== id))}
      />
      <Text>What stands below the files.</Text>
    </Page>
  )
}
