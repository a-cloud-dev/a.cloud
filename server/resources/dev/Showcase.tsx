import { useState, type ReactNode } from 'react'
import { useLocale } from '@/i18n'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { FileNodePicker } from '@/ui/FileNodePicker'
import { Combobox, DateField, Stepper, TimeField, ColorPicker, DisclosureSection, FilterChip, Gallery as PicturePicker, GridPicker, InlineInput, SearchField, Select, SegmentedIcons, Surface, TileButton, ToolbarButton, SplitButton, SuggestList, TagChip, ToggleChip } from '@/ui/kit'
import { RichTextDemo } from './RichTextDemo'
import { CodeIcon, CopyIcon, DownloadIcon, EyeIcon, FileTextIcon, FolderIcon, LayoutGridIcon, ListIcon, MenuIcon, PencilIcon, SheetIcon, StarIcon, Trash2Icon } from 'lucide-react'

function Cell({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} data-demo={title} className="grid content-start gap-3 rounded-md border border-border p-4">
      <h2 className="text-sm font-medium">{title}</h2>
      {children}
    </section>
  )
}

const noop = () => undefined

const MENU: MenuEntry[] = [
  { id: 'plain', label: 'Plain entry', onSelect: noop },
  { id: 'icon', label: 'With icon', icon: PencilIcon, onSelect: noop },
  { id: 'check', label: 'Checked entry', checked: true, onSelect: noop },
  { id: 'unchecked', label: 'Unchecked entry', checked: false, onSelect: noop },
  { id: 'shortcut', label: 'With shortcut', icon: CopyIcon, shortcut: 'Ctrl+C', onSelect: noop },
  { id: 'selected', label: 'Selected entry', description: 'Shown with a light tint and readable text', icon: PencilIcon, selected: true, onSelect: noop },
  { id: 'other', label: 'Describe it', description: 'A second line explains the entry', icon: EyeIcon, onSelect: noop },
  { id: 'preview', label: <span style={{ fontFamily: 'Georgia, serif', fontSize: 18 }}>Serif preview</span>, onSelect: noop },
  { id: 'sub', label: 'Submenu', icon: FolderIcon, submenu: [{ id: 's1', label: 'First', onSelect: noop }, { id: 's2', label: 'Second', onSelect: noop }] },
  { kind: 'separator', id: 'sep' },
  { id: 'disabled', label: 'Disabled entry', disabled: true, onSelect: noop },
  { id: 'danger', label: 'Delete', icon: Trash2Icon, danger: true, onSelect: noop },
]

const FONTS = [
  { value: 'sans', label: <span style={{ fontFamily: 'Roboto, sans-serif' }}>Roboto</span>, text: 'Roboto' },
  { value: 'serif', label: <span style={{ fontFamily: 'Georgia, serif' }}>Georgia</span>, text: 'Georgia' },
  { value: 'mono', label: <span style={{ fontFamily: 'Menlo, monospace' }}>Menlo</span>, text: 'Menlo' },
]

export function Showcase({ touch }: { touch: boolean }) {
  const de = useLocale() === 'de'
  const [align, setAlign] = useState('left')
  const [font, setFont] = useState('sans')
  const [pressed, setPressed] = useState(true)
  const [picking, setPicking] = useState(false)
  const [color, setColor] = useState<string | null>('#4a86e8')
  const [picked, setPicked] = useState<string | null>('b')
  const [colorAnchor, setColorAnchor] = useState<HTMLElement | null>(null)
  const [size, setSize] = useState(11)
  const [family, setFamily] = useState('sans')
  const [day, setDay] = useState<string | null>('2026-12-16')
  const [minutes, setMinutes] = useState(570)
  const [gridAnchor, setGridAnchor] = useState<HTMLElement | null>(null)
  const [surfaceAnchor, setSurfaceAnchor] = useState<HTMLElement | null>(null)
  const [title, setTitle] = useState('Document title')
  const [description, setDescription] = useState('')
  const [filter, setFilter] = useState<string | null>(null)
  const [query, setQuery] = useState('')
  return (
    <div data-touch={touch} className="grid gap-4 p-6" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))' }}>
      <Cell title="Menu">
        <Menu trigger={<ToolbarButton label="Open menu" text="Menu" menu />} entries={MENU} />
      </Cell>
      <Cell title="Select">
        <Select label="Font" value={font} options={FONTS} onChange={setFont} />
      </Cell>
      <Cell title="Inline inputs">
        <InlineInput label="Title" variant="title" height={48} width="100%" value={title} onChange={(event) => setTitle(event.target.value)} />
        <InlineInput label="Description" variant="filled" multiline height={120} width="100%" placeholder="Description" value={description} onChange={(event) => setDescription(event.target.value)} />
      </Cell>
      <Cell title="Rounded surface">
        <ToolbarButton label="Open surface" text="Open surface" menu onClick={(event) => setSurfaceAnchor(event.currentTarget)} />
        <Surface open={surfaceAnchor !== null} anchor={surfaceAnchor} onClose={() => setSurfaceAnchor(null)} label="Rounded surface" rounded padding={16}>
          <p className="text-base">Surface content</p>
        </Surface>
      </Cell>
      <Cell title="Filter and search">
        <SearchField label="Search" placeholder="Search files" clearLabel="Clear" value={query} onChange={setQuery} onClear={() => setQuery('')} />
        <FilterChip label="Type" value={filter} onClear={() => setFilter(null)} entries={[
          { id: 'documents', label: 'Documents', onSelect: () => setFilter('Documents') },
          { id: 'images', label: 'Images', onSelect: () => setFilter('Images') },
        ]} />
        <ToggleChip label="Mine" pressed={pressed} onChange={setPressed} />
      </Cell>
      <Cell title="File picker">
        <ToolbarButton label="Pick a file" text="Pick a file" onClick={() => setPicking(true)} />
        {picking ? <FileNodePicker title="Attach a file" placeholder="Search your files" emptyText="No matching files" search={async (query) => [{ id: 1, name: `${query}.pdf`, mime: 'application/pdf' }]} onPick={() => setPicking(false)} onClose={() => setPicking(false)} /> : null}
      </Cell>
      <Cell title="Disclosure and tile">
        <DisclosureSection title="Suggestions">
          <TileButton onClick={noop}>Project folder</TileButton>
        </DisclosureSection>
      </Cell>
      <Cell title="Segmented icons">
        <SegmentedIcons
          label="Alignment"
          onPick={setAlign}
          items={[
            { id: 'left', icon: ListIcon, label: 'Left', selected: align === 'left' },
            { id: 'center', icon: LayoutGridIcon, label: 'Center', selected: align === 'center' },
            { id: 'right', icon: MenuIcon, label: 'Right', selected: align === 'right' },
            { id: 'justify', icon: LayoutGridIcon, label: 'Justify', selected: align === 'justify', disabled: true },
          ]}
        />
      </Cell>
      <Cell title="Toolbar buttons">
        <div className="flex gap-1">
          <ToolbarButton icon={PencilIcon} label="Normal" shortcut="Ctrl+E" onClick={noop} />
          <ToolbarButton icon={StarIcon} label="Pressed" pressed={pressed} onClick={() => setPressed(!pressed)} />
          <ToolbarButton icon={Trash2Icon} label="Disabled" disabled />
          <SplitButton icon={DownloadIcon} label="Split main" menuLabel="Split menu" entries={MENU.slice(0, 3)} onPress={noop} />
        </div>
      </Cell>
      <Cell title="Color picker">
        <ToolbarButton icon={PencilIcon} label="Colours" menu onClick={(event) => setColorAnchor(event.currentTarget)} />
        <Surface open={colorAnchor !== null} anchor={colorAnchor} onClose={() => setColorAnchor(null)} label="Colours" padding={12}>
          <ColorPicker value={color} documentColors={['#1a73e8', '#d93025']} resetLabel={de ? 'Zurücksetzen' : 'Reset'} documentLabel={de ? 'Im Dokument' : 'Document'} customLabel={de ? 'Eigene Farbe' : 'Custom'} addLabel={de ? 'Hinzufügen' : 'Add'} onPick={(next) => { setColor(next); setColorAnchor(null) }} />
        </Surface>
      </Cell>
      <Cell title="Grid picker">
        <ToolbarButton icon={SheetIcon} label="Table size" menu onClick={(event) => setGridAnchor(event.currentTarget)} />
        <Surface open={gridAnchor !== null} anchor={gridAnchor} onClose={() => setGridAnchor(null)} label="Table size" padding={12}>
          <GridPicker caption={(rows, columns) => `${rows} × ${columns}`} onPick={() => setGridAnchor(null)} />
        </Surface>
      </Cell>
      <Cell title="Inputs">
        <InlineInput label="Find" placeholder="Find" variant="outlined" width={200} />
        <InlineInput label="Title" defaultValue="Untitled" variant="plain" />
        <Stepper label="Font size" value={size} decreaseLabel="Smaller" increaseLabel="Larger" onChange={setSize} />
        <Combobox label="Font" value={family} onChange={setFamily} options={[{ value: 'sans', text: 'Roboto', label: <span style={{ fontFamily: 'Roboto' }}>Roboto</span> }, { value: 'serif', text: 'Georgia', label: <span style={{ fontFamily: 'Georgia' }}>Georgia</span> }]} />
      </Cell>
      <Cell title="Date and time">
        <DateField locale={de ? 'de' : 'en'} label={de ? 'Datum' : 'Date'} openLabel={de ? 'Kalender öffnen' : 'Open calendar'} value={day} onChange={setDay} />
        <TimeField label={de ? 'Zeit' : 'Time'} openLabel={de ? 'Zeiten' : 'Times'} value={minutes} onChange={setMinutes} />
      </Cell>
      <Cell title="Suggestion list">
        <div className="relative h-55">
          <SuggestList open rect={{ left: 24, top: 24, width: 0, height: 0 }} label="Suggestions" active={1} emptyText="Nothing found" onPick={noop}
            items={[
              { id: 'h1', label: de ? 'Überschrift 1' : 'Heading 1', description: de ? 'Große Überschrift' : 'Large heading', icon: FileTextIcon, group: de ? 'Text' : 'Text' },
              { id: 'tb', label: de ? 'Tabelle' : 'Table', description: de ? 'Zeilen und Spalten' : 'Rows and columns', icon: SheetIcon, group: de ? 'Text' : 'Text' },
              { id: 'cd', label: 'Code', icon: CodeIcon, group: de ? 'Blöcke' : 'Blocks' },
            ]} />
        </div>
      </Cell>
      <Cell title="Tag chips">
        <div className="flex gap-2">
          <TagChip label="handbook" onClick={noop} onDelete={noop} />
          <TagChip label="👍 3" selected onClick={noop} />
        </div>
      </Cell>
      <Cell title="Rich text">
        <RichTextDemo />
      </Cell>
      <Cell title="Picture gallery">
        <PicturePicker
          selected={picked}
          onPick={setPicked}
          columns={3}
          items={[
            { id: 'a', label: de ? 'Überschrift' : 'Heading', preview: <div className="w-full"><div className="mb-1 h-2 w-3/5 rounded-xs bg-foreground" /><div className="h-1 w-11/12 rounded-xs bg-border" /></div> },
            { id: 'b', label: de ? 'Tabelle' : 'Table', preview: <div className="grid w-full grid-cols-3 gap-0.5">{Array.from({ length: 9 }, (_, index) => <div key={index} className={index < 3 ? 'h-2 bg-primary' : 'h-2 bg-border'} />)}</div> },
            { id: 'c', label: de ? 'Zitat' : 'Quote', preview: <div className="w-full border-l-2 border-primary pl-1.5"><div className="h-1 w-4/5 rounded-xs bg-muted-foreground" /></div> },
          ]}
        />
      </Cell>
    </div>
  )
}
