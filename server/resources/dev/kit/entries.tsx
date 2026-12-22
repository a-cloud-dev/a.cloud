import { CopyIcon, EyeIcon, FolderIcon, PencilIcon, Trash2Icon } from 'lucide-react'
import type { MenuEntry } from '@/ui/Menu'
import { noop } from './Cell'

export const MENU: MenuEntry[] = [
  { id: 'plain', label: 'Plain entry', onSelect: noop },
  { id: 'icon', label: 'With icon', icon: PencilIcon, onSelect: noop },
  { id: 'check', label: 'Checked entry', checked: true, onSelect: noop },
  { id: 'unchecked', label: 'Unchecked entry', checked: false, onSelect: noop },
  { id: 'shortcut', label: 'With shortcut', icon: CopyIcon, shortcut: 'Ctrl+C', onSelect: noop },
  { id: 'selected', label: 'Selected entry', description: 'Shown with a light tint and readable text', icon: PencilIcon, selected: true, onSelect: noop },
  { id: 'other', label: 'Describe it', description: 'A second line explains the entry', icon: EyeIcon, onSelect: noop },
  { id: 'sub', label: 'Submenu', icon: FolderIcon, submenu: [{ id: 's1', label: 'First', onSelect: noop }, { id: 's2', label: 'Second', onSelect: noop }] },
  { kind: 'separator', id: 'sep' },
  { id: 'disabled', label: 'Disabled entry', disabled: true, onSelect: noop },
  { id: 'danger', label: 'Delete', icon: Trash2Icon, danger: true, onSelect: noop },
]

export const FONTS = [
  { value: 'sans', label: <span style={{ fontFamily: 'Roboto, sans-serif' }}>Roboto</span>, text: 'Roboto' },
  { value: 'serif', label: <span style={{ fontFamily: 'Georgia, serif' }}>Georgia</span>, text: 'Georgia' },
  { value: 'mono', label: <span style={{ fontFamily: 'Menlo, monospace' }}>Menlo</span>, text: 'Menlo' },
]
