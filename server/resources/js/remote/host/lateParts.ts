import type { ComponentType } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import { readyView } from '@/ui/readyView'

type Rare = typeof import('./rareParts.ts')

const LATE: ReadonlySet<string> = new Set<TreeNode['type']>(['Banner', 'Board', 'CommandPicker', 'Crumbs', 'FileActions', 'FileBar', 'FilePicker', 'NameField', 'PeopleField', 'Ribbon', 'SelectionBar', 'Surface', 'Table', 'TitleField', 'Tree'])

const prepares: (() => Promise<void>)[] = []
let isReady = false
let fetching: Promise<Rare> | null = null

const rare = (): Promise<Rare> =>
  (fetching ??= import('./rareParts.ts').catch((reason: unknown) => {
    fetching = null
    throw reason
  }))

function part<P extends object>(pick: (parts: Rare) => ComponentType<P>): ComponentType<P> {
  const { View, prepare } = readyView<P>(() => rare().then(pick))
  prepares.push(prepare)
  return View
}

export const BoardPart = part((parts) => parts.BoardPart)
export const FileBarPart = part((parts) => parts.FileBarPart)
export const RemoteBanner = part((parts) => parts.RemoteBanner)
export const RemoteCommandPicker = part((parts) => parts.RemoteCommandPicker)
export const RemoteCrumbs = part((parts) => parts.RemoteCrumbs)
export const RemoteFileActions = part((parts) => parts.RemoteFileActions)
export const RemoteFilePicker = part((parts) => parts.RemoteFilePicker)
export const RemoteNameField = part((parts) => parts.RemoteNameField)
export const RemotePeopleField = part((parts) => parts.RemotePeopleField)
export const RemoteSelectionBar = part((parts) => parts.RemoteSelectionBar)
export const RemoteSurface = part((parts) => parts.RemoteSurface)
export const RemoteTable = part((parts) => parts.RemoteTable)
export const RemoteTitleField = part((parts) => parts.RemoteTitleField)
export const RemoteTree = part((parts) => parts.RemoteTree)
export const RibbonPart = part((parts) => parts.RibbonPart)

export async function prepareLateParts(): Promise<void> {
  await Promise.all(prepares.map((prepare) => prepare()))
  isReady = true
}

export const lateFor = (types: readonly string[]): Promise<void> | undefined => (isReady || !types.some((type) => LATE.has(type)) ? undefined : prepareLateParts())
