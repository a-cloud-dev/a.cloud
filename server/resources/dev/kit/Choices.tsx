import { useState } from 'react'
import { AlignCenterIcon, AlignJustifyIcon, AlignLeftIcon, AlignRightIcon, LayoutGridIcon, ListIcon } from 'lucide-react'
import { useLocale } from '@/i18n'
import { Checkbox, Switch } from '@/ui/Fields'
import { ChoiceGroup, FilterChip, Gallery as PicturePicker, MultiSelectField, Select, ToggleChip } from '@/ui/kit'
import { PreviewButton } from '@/ui/PreviewButton'
import { RadioList } from '@/ui/RadioList'
import { SegmentedControl } from '@/ui/SegmentedControl'
import { Slider } from '@/ui/Slider'
import { Cell, Group, Row, Wide } from './Cell'
import { FONTS } from './entries'

export function Choices() {
  const de = useLocale() === 'de'
  const [font, setFont] = useState('sans')
  const [align, setAlign] = useState('left')
  const [view, setView] = useState('list')
  const [role, setRole] = useState('viewer')
  const [reply, setReply] = useState('yes')
  const [on, setOn] = useState(true)
  const [mine, setMine] = useState(true)
  const [zoom, setZoom] = useState(60)
  const [filter, setFilter] = useState<string | null>(null)
  const [owner, setOwner] = useState<string | null>('Ada')
  const [picked, setPicked] = useState<string | null>('b')
  const [groups, setGroups] = useState<string[]>(['design'])
  return (
    <Group title="Choices">
      <Cell title="Select">
        <Select label="Font" value={font} options={FONTS} onChange={setFont} />
        <Wide><Select field label="Role" value={role} options={[{ value: 'viewer', label: 'Viewer' }, { value: 'editor', label: 'Editor' }]} onChange={setRole} /></Wide>
      </Cell>
      <Cell title="Several choices">
        <Wide><MultiSelectField label="Groups" options={[{ id: 'design', label: 'Design' }, { id: 'sales', label: 'Sales' }]} value={groups} onChange={(next) => setGroups([...next])} /></Wide>
      </Cell>
      <Cell title="Filters">
        <Row>
          <FilterChip label="Type" value={filter} onClear={() => setFilter(null)} entries={[
            { id: 'documents', label: 'Documents', onSelect: () => setFilter('Documents') },
            { id: 'images', label: 'Images', onSelect: () => setFilter('Images') },
          ]} />
          <FilterChip label="Owner" value={owner} onClear={() => setOwner(null)} entries={[{ id: 'ada', label: 'Ada', onSelect: () => setOwner('Ada') }]} />
          <ToggleChip label="Mine" pressed={mine} onChange={setMine} />
          <ToggleChip label="Starred" pressed={!mine} onChange={(next) => setMine(!next)} />
        </Row>
      </Cell>
      <Cell title="Segmented control">
        <SegmentedControl label="View" value={view} onChange={setView} items={[{ id: 'list', label: 'List', icon: ListIcon }, { id: 'grid', label: 'Grid', icon: LayoutGridIcon }]} />
        <SegmentedControl iconOnly label="Alignment" value={align} onChange={setAlign} items={[
          { id: 'left', icon: AlignLeftIcon, label: 'Left' },
          { id: 'center', icon: AlignCenterIcon, label: 'Center' },
          { id: 'right', icon: AlignRightIcon, label: 'Right' },
          { id: 'justify', icon: AlignJustifyIcon, label: 'Justify' },
        ]} />
        <ChoiceGroup label="Reply" value={reply} onChange={setReply} options={[{ id: 'yes', label: 'Yes' }, { id: 'maybe', label: 'Maybe' }, { id: 'no', label: 'No' }]} />
      </Cell>
      <Cell title="Switch and checkbox">
        <Row>
          <Switch label="Notifications" checked={on} onChange={setOn} />
          <Switch label="Off" checked={!on} onChange={(next) => setOn(!next)} />
          <Switch label="Disabled" checked={false} onChange={setOn} disabled />
        </Row>
        <Checkbox label="Show hidden files" defaultChecked />
        <Checkbox label="Send a copy" />
        <Checkbox label="Not available" disabled />
      </Cell>
      <Cell title="Radio list">
        <Wide><RadioList label="Who can open it" value={role} onChange={setRole} options={[{ id: 'viewer', label: 'Viewer', hint: 'Can read and download' }, { id: 'editor', label: 'Editor', hint: 'Can also change it' }]} /></Wide>
      </Cell>
      <Cell title="Slider">
        <Wide><Slider label="Zoom" value={zoom} min={0} max={100} step={5} onChange={setZoom} /></Wide>
      </Cell>
      <Cell title="Preview buttons">
        <div className="grid w-full grid-cols-3 gap-2">
          {[0, 1, 2].map((index) => <PreviewButton key={index} layout="card" selected={index === 1} aria-pressed={index === 1}><span className="block h-10 rounded-sm bg-muted" /><span className="text-xs">{index + 1}</span></PreviewButton>)}
        </div>
      </Cell>
      <Cell title="Picture gallery">
        <Wide>
          <PicturePicker selected={picked} onPick={setPicked} columns={3} items={[
            { id: 'a', label: de ? 'Überschrift' : 'Heading', preview: <div className="w-full"><div className="mb-1 h-2 w-3/5 rounded-xs bg-foreground" /><div className="h-1 w-11/12 rounded-xs bg-border" /></div> },
            { id: 'b', label: de ? 'Tabelle' : 'Table', preview: <div className="grid w-full grid-cols-3 gap-0.5">{Array.from({ length: 9 }, (_, index) => <div key={index} className={index < 3 ? 'h-2 bg-primary' : 'h-2 bg-border'} />)}</div> },
            { id: 'c', label: de ? 'Zitat' : 'Quote', preview: <div className="w-full border-l-2 border-primary pl-1.5"><div className="h-1 w-4/5 rounded-xs bg-muted-foreground" /></div> },
          ]} />
        </Wide>
      </Cell>
    </Group>
  )
}
