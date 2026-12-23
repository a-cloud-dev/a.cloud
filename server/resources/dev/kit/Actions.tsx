import { useState } from 'react'
import { BoldIcon, DownloadIcon, EyeIcon, FileTextIcon, ItalicIcon, PencilIcon, PlusIcon, StarIcon, Trash2Icon, UnderlineIcon, UploadIcon } from 'lucide-react'
import { Button, IconButton } from '@/ui/Button'
import { FileButton } from '@/ui/FileButton'
import { ToolbarButton } from '@/ui/kit'
import { SplitAction } from '@/ui/SplitAction'
import { ExpandButton, SortButton, StarButton } from '@/ui/StateButtons'
import { ToolbarDivider } from '@/ui/ToolbarDivider'
import { Cell, Group, noop, Row, Wide } from './Cell'
import { MENU } from './entries'

export function Actions() {
  const [pressed, setPressed] = useState(true)
  return (
    <Group title="Actions">
      <Cell title="Buttons">
        <Row>
          <Button variant="filled" icon={PlusIcon}>New</Button>
          <Button variant="outlined" icon={UploadIcon}>Import</Button>
          <Button variant="tonal">Set up</Button>
          <Button variant="text">Cancel</Button>
          <Button variant="danger">Delete</Button>
        </Row>
        <Row>
          <Button variant="filled" disabled>Create</Button>
          <Button variant="outlined" disabled>Import</Button>
          <Button variant="tonal" disabled>Set up</Button>
          <Button variant="text" disabled>Cancel</Button>
        </Row>
        <Row>
          <Button variant="filled" compact>Save</Button>
          <Button variant="outlined" compact>Next</Button>
          <Button variant="tonal" compact>Add</Button>
          <Button variant="text" compact>Skip</Button>
        </Row>
      </Cell>
      <Cell title="Full width actions">
        <Wide><Button variant="filled" icon={PlusIcon} align="start" block>New</Button></Wide>
        <Wide><SplitAction icon={FileTextIcon} label="New document" menuLabel="More" entries={MENU.slice(0, 3)} onClick={noop} /></Wide>
        <Wide><Button variant="filled" large block>Sign in</Button></Wide>
        <Wide><Button variant="outlined" wrap block>A suggestion that is long enough to need a second line inside a narrow panel</Button></Wide>
      </Cell>
      <Cell title="Button tones">
        <Row>
          {(['default', 'muted', 'accent', 'danger'] as const).map((tone) => <Button key={tone} tone={tone} icon={StarIcon}>{tone}</Button>)}
        </Row>
        <Row>
          <Button variant="name">A name as a link</Button>
          <Button variant="field">A field that opens a picker</Button>
        </Row>
      </Cell>
      <Cell title="Icon buttons">
        <Row>
          <IconButton icon={EyeIcon} label="Preview" />
          <IconButton icon={EyeIcon} label="Pressed" aria-pressed />
          <IconButton icon={StarIcon} tone="accent" label="Accent" />
          <IconButton icon={Trash2Icon} label="Disabled" disabled />
          <IconButton small icon={PencilIcon} label="Small" />
          <StarButton starred label="Starred" onClick={noop} />
          <StarButton starred={false} label="Not starred" onClick={noop} />
          <ExpandButton open label="Collapse" />
          <ExpandButton open={false} label="Expand" />
        </Row>
        <Row>
          <SortButton label="Name" direction="asc" end onClick={noop} />
          <SortButton label="Size" direction={null} onClick={noop} />
        </Row>
      </Cell>
      <Cell title="Toolbar buttons">
        <Row>
          <ToolbarButton icon={BoldIcon} label="Bold" shortcut="Ctrl+B" pressed={pressed} onClick={() => setPressed(!pressed)} />
          <ToolbarButton icon={ItalicIcon} label="Italic" onClick={noop} />
          <ToolbarButton icon={UnderlineIcon} label="Underline" onClick={noop} />
          <ToolbarDivider />
          <ToolbarButton icon={Trash2Icon} label="Disabled" disabled />
        </Row>
      </Cell>
      <Cell title="File button">
        <Row>
          <FileButton icon={UploadIcon} label="Upload a file" onPick={noop} />
          <FileButton variant="icon" icon={DownloadIcon} label="Choose a file" onPick={noop} />
        </Row>
      </Cell>
    </Group>
  )
}
