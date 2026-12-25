import { useState } from 'react'
import { CodeIcon, FileTextIcon, PaletteIcon, SheetIcon, StarIcon } from 'lucide-react'
import { useLocale } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Dialog } from '@/ui/Dialog'
import { Drawer } from '@/ui/Drawer'
import { EmojiPicker } from '@/ui/EmojiPicker'
import { TextField } from '@/ui/Fields'
import { FileNodePicker } from '@/ui/FileNodePicker'
import { ColorPicker, GridPicker, ToolbarButton } from '@/ui/kit'
import { Menu } from '@/ui/Menu'
import { Popover } from '@/ui/Popover'
import { SuggestMenu } from '@/ui/SuggestMenu'
import { Cell, Group, noop, Row } from './Cell'
import { MENU } from './entries'

export function Overlays() {
  const de = useLocale() === 'de'
  const [color, setColor] = useState<string | null>('#4a86e8')
  const [colorAnchor, setColorAnchor] = useState<HTMLElement | null>(null)
  const [gridAnchor, setGridAnchor] = useState<HTMLElement | null>(null)
  const [suggestAt, setSuggestAt] = useState<DOMRect | null>(null)
  const [opened, setOpened] = useState<'dialog' | 'drawer' | 'picker' | null>(null)
  const close = () => setOpened(null)
  return (
    <Group title="Overlays">
      <Cell title="Menu">
        <Menu trigger={<Button variant="outlined">Open menu</Button>} entries={MENU} />
        <Menu restoreFocus={false} trigger={<Button variant="outlined">Split menu</Button>} entries={MENU} />
      </Cell>
      <Cell title="Popover">
        <Popover label="Popover" size="menu" padding="roomy" trigger={<Button variant="outlined">Open popover</Button>}>
          <p className="text-sm">A small panel at the control it belongs to.</p>
        </Popover>
      </Cell>
      <Cell title="Pickers">
        <Row>
          <ToolbarButton icon={PaletteIcon} label="Colours" menu onClick={(event) => setColorAnchor(event.currentTarget)} />
          <ToolbarButton icon={SheetIcon} label="Table size" menu onClick={(event) => setGridAnchor(event.currentTarget)} />
          <EmojiPicker label="Emoji" onPick={noop} />
        </Row>
        <Popover target={colorAnchor} onOpenChange={() => setColorAnchor(null)} label="Colours" padding="roomy">
          <ColorPicker value={color} documentColors={['#1a73e8', '#d93025']} resetLabel={de ? 'Zurücksetzen' : 'Reset'} documentLabel={de ? 'Im Dokument' : 'Document'} customLabel={de ? 'Eigene Farbe' : 'Custom'} addLabel={de ? 'Hinzufügen' : 'Add'} onPick={(next) => { setColor(next); setColorAnchor(null) }} />
        </Popover>
        <Popover target={gridAnchor} onOpenChange={() => setGridAnchor(null)} label="Table size" padding="roomy">
          <GridPicker caption={(rows, columns) => `${rows} × ${columns}`} onPick={() => setGridAnchor(null)} />
        </Popover>
      </Cell>
      <Cell title="Suggestion list">
        <Button variant="outlined" onClick={(event) => setSuggestAt(suggestAt ? null : event.currentTarget.getBoundingClientRect())}>{de ? 'Vorschläge zeigen' : 'Show suggestions'}</Button>
        <SuggestMenu open={suggestAt !== null} rect={suggestAt} label="Suggestions" active={1} emptyText="Nothing found" onPick={() => setSuggestAt(null)} onClose={() => setSuggestAt(null)} items={[
          { id: 'h1', label: de ? 'Überschrift 1' : 'Heading 1', description: de ? 'Große Überschrift' : 'Large heading', icon: FileTextIcon, group: 'Text' },
          { id: 'tb', label: de ? 'Tabelle' : 'Table', description: de ? 'Zeilen und Spalten' : 'Rows and columns', icon: SheetIcon, group: 'Text' },
          { id: 'cd', label: 'Code', icon: CodeIcon, group: de ? 'Blöcke' : 'Blocks' },
        ]} />
      </Cell>
      <Cell title="Dialog and drawer">
        <Row>
          <Button variant="outlined" onClick={() => setOpened('dialog')}>Open dialog</Button>
          <Button variant="outlined" onClick={() => setOpened('drawer')}>Open drawer</Button>
          <Button variant="outlined" onClick={() => setOpened('picker')}>Pick a file</Button>
        </Row>
        <Dialog open={opened === 'dialog'} onOpenChange={close} title="Invite someone" description="They get a link by mail." closeLabel="Close" actions={<><Button onClick={close}>Cancel</Button><Button variant="filled" onClick={close}>Invite</Button></>}>
          <TextField label="Mail address" />
        </Dialog>
        <Drawer open={opened === 'drawer'} onOpenChange={close} title="Details" side="right"><p className="p-4 text-sm">Details on a narrow screen.</p></Drawer>
        {opened === 'picker' ? <FileNodePicker title="Attach a file" placeholder="Search your files" emptyText="No matching files" nothingYet="No files yet" search={async (query) => [{ id: 1, name: `${query}.pdf`, mime: 'application/pdf' }]} onPick={close} onClose={close} /> : null}
      </Cell>
      <Cell title="Tooltip">
        <IconButton icon={StarIcon} label="Add to favourites" />
      </Cell>
    </Group>
  )
}
