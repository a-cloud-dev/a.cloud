import type { TreeNode } from '@a-cloud/ui/check'
import { lateFile } from './lateFile.ts'

type Names = ReadonlySet<string>
const named = (...types: TreeNode['type'][]): Names => new Set(types)

const comments = lateFile(() => import('./comment.tsx'))
const open = lateFile(() => import('./openParts.ts'))
const pickers = lateFile(() => import('./pickers.tsx'))
const popups = lateFile(() => import('./cellPopups.ts'))
const rare = lateFile(() => import('./rareParts.ts'))
const tables = lateFile(() => import('./tables.tsx'))

const FILES = [
  { file: comments, names: named('Comment') },
  { file: open, names: named('FileBar', 'Surface') },
  { file: pickers, names: named('ColourField', 'DateField', 'DropArea', 'FileField', 'MomentPicker', 'MultiSelectField', 'TimeField') },
  { file: rare, names: named('Banner', 'Board', 'CommandPicker', 'DockWindow', 'FileActions', 'FilePicker', 'KeyHelp', 'NameField', 'PeopleField', 'ReadingRequest', 'Ribbon', 'SelectionBar') },
  { file: tables, names: named('Table') },
]

export const FileBarPart = open.part((parts) => parts.FileBarPart)
export const RemoteSurface = open.part((parts) => parts.RemoteSurface)

export const RemoteComment = comments.part((parts) => parts.RemoteComment)

export const RemotePicker = pickers.part((parts) => parts.RemotePicker)

export const ChoicePopup = popups.part((parts) => parts.ChoicePopup)
export const DayPopup = popups.part((parts) => parts.DayPopup)

export const RemoteBanner = rare.part((parts) => parts.RemoteBanner)
export const BoardPart = rare.part((parts) => parts.BoardPart)
export const RemoteCommandPicker = rare.part((parts) => parts.RemoteCommandPicker)
export const RemoteDockWindow = rare.part((parts) => parts.RemoteDockWindow)
export const RemoteFileActions = rare.part((parts) => parts.RemoteFileActions)
export const RemoteFilePicker = rare.part((parts) => parts.RemoteFilePicker)
export const RemoteKeyHelp = rare.part((parts) => parts.RemoteKeyHelp)
export const RemoteNameField = rare.part((parts) => parts.RemoteNameField)
export const RemotePeopleField = rare.part((parts) => parts.RemotePeopleField)
export const RemoteReadingRequest = rare.part((parts) => parts.RemoteReadingRequest)
export const RemoteSelectionBar = rare.part((parts) => parts.RemoteSelectionBar)
export const RibbonPart = rare.part((parts) => parts.RibbonPart)

export const RemoteTable = tables.part((parts) => parts.RemoteTable)

export async function prepareLateParts(): Promise<void> {
  await open.prepare()
  await Promise.all([comments.prepare(), rare.prepare(), pickers.prepare(), popups.prepare(), tables.prepare()])
}

export function lateFor(types: readonly string[]): Promise<unknown> | undefined {
  const missing = FILES.filter(({ file, names }) => !file.isReady() && types.some((type) => names.has(type)))
  return missing.length > 0 ? Promise.all(missing.map(({ file }) => file.prepare())) : undefined
}
