import { useState } from 'react'
import type { TreeNode } from '@a-cloud/ui/check'
import type { FileBarPlainAction, FileBarPlainItem } from '@a-cloud/ui/filebar'
import { createFileState, type OpenFile } from '@/ui/fileBar/state'
import { useAppFile } from '@/ui/hooks/appBar'
import { useFed } from '@/ui/hooks/useFed'
import { useGivenFile } from './fileActions.tsx'
import type { Session } from './session.ts'
import { stateNode } from './stateNode.ts'

type Node = Extract<TreeNode, { type: 'FileBar' }>
type Entry = FileBarPlainAction | FileBarPlainItem
type Cloud = NonNullable<Entry['cloud']>

const withItems = (action: FileBarPlainAction): Entry[] => [action, ...(action.items ?? [])]

function iconOf(session: Session, icon: Node['props']['icon']): OpenFile['icon'] {
  if (typeof icon === 'string') return icon
  const { id, assets } = session.plugin
  return assets ? { src: `/plugin-surface/${id}/${assets}/files/${icon.asset}` } : 'file'
}

export function FileBarPart({ session, node }: { session: Session; node: Node }) {
  const { icon, back, search, node: file } = node.props
  const start = node.props.start ?? []
  const end = node.props.end ?? []
  const [state] = useState(() => createFileState())
  useFed(session.subscribe, () => stateNode(session, node.id, 'FileBarState')?.props, state.take)

  const clouds = new Map([...start, ...end].flatMap(withItems).flatMap((entry): [string, Cloud][] => (entry.cloud ? [[entry.id, entry.cloud]] : [])))
  const given = useGivenFile(session.plugin.id, file === undefined ? null : Number(file), [...clouds.values()])
  const isShown = ({ cloud }: Entry) => cloud === undefined || given.offered.includes(cloud)
  const shown = (actions: readonly FileBarPlainAction[]) => actions.filter(isShown).map((action) => (action.items ? { ...action, items: action.items.filter(isShown) } : action))

  const listens = (name: string) => node.events.includes(name)
  const tell = (name: string, detail: string | null) => {
    if (listens(name)) session.emit(node.id, name, detail)
  }
  const tellAndReturn = (name: string, detail: string) => {
    tell(name, detail)
    session.focusSurface()
  }
  const press = (id: string) => {
    const cloud = clouds.get(id)
    if (cloud) void given.run(cloud)
    else tellAndReturn('action', id)
  }
  const href = session.link(back?.to ?? '/') ?? undefined
  useAppFile({
    state,
    icon: iconOf(session, icon),
    back: back && (listens('back') ? { label: back.label, go: () => tell('back', null) } : { label: back.label, href, go: () => undefined }),
    start: shown(start),
    end: shown(end),
    search: search && { placeholder: search.placeholder, commands: search.commands ?? [], find: listens('search') ? (text) => tellAndReturn('search', text) : undefined },
    press,
    focus: session.focusSurface,
    pressTitle: listens('title') ? () => tell('title', null) : undefined,
    rename: listens('rename') ? (name) => tellAndReturn('rename', name) : undefined,
  })
  return given.opened
}
