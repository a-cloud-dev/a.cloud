import type { TreeNode } from '@a-cloud/ui/check'
import { lateFile } from './lateFile.ts'

type Names = ReadonlySet<string>
const named = (...types: TreeNode['type'][]): Names => new Set(types)

const open = lateFile(() => import('./openParts.ts'))
const rare = lateFile(() => import('./rareParts.ts'))

const FILES = [
  { file: open, names: named('FileBar', 'Surface') },
  { file: rare, names: named('Board', 'CommandPicker', 'FileActions', 'FilePicker', 'NameField', 'PeopleField', 'Ribbon', 'SelectionBar') },
]

export const FileBarPart = open.part((parts) => parts.FileBarPart)
export const RemoteSurface = open.part((parts) => parts.RemoteSurface)

export const BoardPart = rare.part((parts) => parts.BoardPart)
export const RemoteCommandPicker = rare.part((parts) => parts.RemoteCommandPicker)
export const RemoteFileActions = rare.part((parts) => parts.RemoteFileActions)
export const RemoteFilePicker = rare.part((parts) => parts.RemoteFilePicker)
export const RemoteNameField = rare.part((parts) => parts.RemoteNameField)
export const RemotePeopleField = rare.part((parts) => parts.RemotePeopleField)
export const RemoteSelectionBar = rare.part((parts) => parts.RemoteSelectionBar)
export const RibbonPart = rare.part((parts) => parts.RibbonPart)

export async function prepareLateParts(): Promise<void> {
  await open.prepare()
  await rare.prepare()
}

export function lateFor(types: readonly string[]): Promise<unknown> | undefined {
  const missing = FILES.filter(({ file, names }) => !file.isReady() && types.some((type) => names.has(type)))
  return missing.length > 0 ? Promise.all(missing.map(({ file }) => file.prepare())) : undefined
}
