import { useState } from 'react'
import { CalendarDaysIcon, EyeIcon, FileTextIcon, HardDriveIcon, UsersIcon } from 'lucide-react'
import { useLocale } from '@/i18n'
import { AppMark } from '@/ui/AppMark'
import { Avatar } from '@/ui/Avatar'
import { Button } from '@/ui/Button'
import { Card } from '@/ui/Card'
import { Disclosure } from '@/ui/Disclosure'
import { FileTypeIcon } from '@/ui/FileTypeIcon'
import { Item, List } from '@/ui/List'
import { Dot, Properties, Property, StatusChip, Tag, TagChip } from '@/ui/kit'
import { RowCheck } from '@/ui/RowCheck'
import { Section } from '@/ui/Section'
import { SettingRow } from '@/ui/SettingRow'
import { StatTile } from '@/ui/StatTile'
import { Switch } from '@/ui/Fields'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { Tile } from '@/ui/Tile'
import adminMark from '@/apps/marks/admin.svg'
import filesMark from '@/apps/marks/files.svg'
import homeMark from '@/apps/marks/home.svg'
import { RichTextDemo } from '../RichTextDemo'
import { Cell, Group, noop, Row, Wide } from './Cell'

const FILES = [
  { name: 'Contracts', mime: 'inode/directory', dir: true, size: '4 files' },
  { name: 'budget.xlsx', mime: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', dir: false, size: '18 KB' },
  { name: 'plan.docx', mime: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', dir: false, size: '42 KB' },
  { name: 'report.pdf', mime: 'application/pdf', dir: false, size: '2 MB' },
  { name: 'photo.png', mime: 'image/png', dir: false, size: '640 KB' },
]

export function Display() {
  const de = useLocale() === 'de'
  const [checked, setChecked] = useState<string[]>(['plan.docx'])
  const [on, setOn] = useState(true)
  return (
    <Group title="Content">
      <Cell title="Card with a table">
        <Wide>
          <Card flush label="Files" footer={<Button compact>{de ? 'Weiter' : 'Next'}</Button>}>
            <Table>
              <TableHeader><TableRow><TableHead>Name</TableHead><TableHead>{de ? 'Größe' : 'Size'}</TableHead></TableRow></TableHeader>
              <TableBody>
                {FILES.map((file) => (
                  <TableRow key={file.name}>
                    <TableCell>
                      <span className="flex items-center gap-3">
                        <RowCheck label={file.name} checked={checked.includes(file.name)} onChange={(next) => setChecked(next ? [...checked, file.name] : checked.filter((name) => name !== file.name))} />
                        <FileTypeIcon mime={file.mime} name={file.name} isDir={file.dir} size={20} />
                        {file.name}
                      </span>
                    </TableCell>
                    <TableCell>{file.size}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </Card>
        </Wide>
      </Cell>
      <Cell title="List">
        <Wide>
          <List label="People">
            <Item leading={<Avatar name="Ada Admin" />} title="Ada Admin" description="ada@example.org" trailing={<StatusChip label="Owner" />} />
            <Item leading={<Avatar name="Grace Hopper" />} title="Grace Hopper" description="grace@example.org" trailing={<StatusChip label="Active" signal="green" />} />
            <Item icon={UsersIcon} title="Design" description="12 people" selected />
          </List>
        </Wide>
      </Cell>
      <Cell title="Identity">
        <Row>
          <AppMark src={filesMark} /><AppMark src={adminMark} /><AppMark src={homeMark} /><AppMark />
        </Row>
        <Row>
          <Avatar name="Ada Admin" size={40} /><Avatar name="Grace Hopper" /><Avatar name="Alan Turing" size={24} /><Avatar name="Katherine Johnson" size={20} />
        </Row>
      </Cell>
      <Cell title="Chips and labels">
        <Row>
          <StatusChip label={de ? 'Entwurf' : 'Draft'} tone="warning" />
          <StatusChip label="Active" signal="green" />
          <StatusChip label={de ? 'Geschützt' : 'Restricted'} icon={EyeIcon} />
          <Tag signal="blue">{de ? 'Etikett' : 'Tag'}</Tag>
          <Dot signal="red" />
        </Row>
        <Row>
          <TagChip label="handbook" onClick={noop} onDelete={noop} />
          <TagChip label="👍 3" selected onClick={noop} />
          <TagChip label="👍 1" selected={false} onClick={noop} />
        </Row>
      </Cell>
      <Cell title="Card and settings">
        <Wide>
          <Card title="Notifications" description="Choose what reaches you." actions={<Button variant="outlined" compact>Reset</Button>}>
            <SettingRow title="Mentions" description="When someone writes your name"><Switch label="Mentions" checked={on} onChange={setOn} /></SettingRow>
            <SettingRow title="Weekly summary"><Switch label="Weekly summary" checked={!on} onChange={(next) => setOn(!next)} /></SettingRow>
          </Card>
        </Wide>
      </Cell>
      <Cell title="Tiles">
        <div className="grid w-full grid-cols-2 gap-2">
          <Tile leading={<FileTypeIcon mime="application/pdf" name="a.pdf" isDir={false} size={20} />} title="report.pdf" description="Today" onClick={noop} />
          <Tile leading={<FileTypeIcon mime="image/png" name="a.png" isDir={false} size={20} />} title="photo.png" description="Yesterday" onClick={noop} selected />
          <StatTile icon={HardDriveIcon} label="Storage" value="12.4 GB" hint="of 50 GB" />
          <StatTile icon={CalendarDaysIcon} label="Events" value="7" hint="this week" />
        </div>
      </Cell>
      <Cell title="Properties">
        <Wide>
          <Properties label="Details">
            <Property label="Owner">Ada Admin</Property>
            <Property label="Status"><StatusChip label="Active" signal="green" /></Property>
            <Property label="Changed">Dec 22, 2026</Property>
          </Properties>
        </Wide>
      </Cell>
      <Cell title="Sections">
        <Wide>
          <Section divided title={de ? 'Zuletzt geöffnet' : 'Recently opened'} actions={<Button compact icon={FileTextIcon}>{de ? 'Alle' : 'All'}</Button>}>
            <p className="text-sm text-muted-foreground">plan.docx, budget.xlsx</p>
          </Section>
          <Disclosure title="Advanced"><p className="text-sm text-muted-foreground">Rarely needed settings.</p></Disclosure>
        </Wide>
      </Cell>
      <Cell title="Rich text">
        <Wide><RichTextDemo /></Wide>
      </Cell>
    </Group>
  )
}
