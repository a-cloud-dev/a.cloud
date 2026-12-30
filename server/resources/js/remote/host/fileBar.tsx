import { useState } from 'react'
import type { FileBarPlainAction, FileBarPlainItem } from '@a-cloud/ui/filebar'
import { createFileState, type OpenFile } from '@/ui/fileBar/state'
import { useBarPart } from '@/ui/appBar'
import { useFed } from '@/remote/host/useFed'
import { useGivenFile } from './fileActions.tsx'
import { useBegin } from './useBegin.ts'
import type { NodeOf, PartProps } from './part.ts'
import { assetAddress } from './pageFiles.ts'
import type { Session } from './session.ts'
import { stateNode } from './stateNode.ts'

type Node = NodeOf<'FileBar'>
type Entry = FileBarPlainAction | FileBarPlainItem
type Cloud = NonNullable<Entry['cloud']>

const withItems = (action: FileBarPlainAction): Entry[] => [action, ...(action.items ?? [])]

function iconOf(session: Session, icon: Node['props']['icon']): OpenFile['icon'] {
  if (typeof icon === 'string') return icon
  const src = assetAddress(session.plugin, icon.asset)
  return src === null ? 'file' : { src }
}

export function FileBarPart({ session, node }: PartProps<'FileBar'>) {
  const { icon, back, search, node: file } = node.props
  const start = node.props.start ?? []
  const end = node.props.end ?? []
  const [state] = useState(() => createFileState())
  useFed(session.subscribe, () => stateNode(session, node.id, 'FileBarState')?.props, state.take)

  const clouds = new Map([...start, ...end].flatMap(withItems).flatMap((entry): [string, Cloud][] => (entry.cloud ? [[entry.id, entry.cloud]] : [])))
  const asked = [...clouds.values()]
  const given = useGivenFile(session.plugin.id, file === undefined ? null : Number(file), asked.filter((cloud) => cloud !== 'begin'), asked.length > 0)
  const beginning = useBegin(session)
  const known = given.entry && { title: given.entry.name, files: [{ node: given.entry.id }] }
  const offers = known ? beginning.offers({ with: known }) : []
  const isShown = ({ cloud }: Entry) => cloud === undefined || (cloud === 'begin' ? offers.length > 0 : given.offered.includes(cloud))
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
    if (cloud === 'begin') return known ? beginning.run(offers, known) : undefined
    if (cloud) void given.run(cloud)
    else tellAndReturn('action', id)
  }
  const href = session.link(back?.to ?? '/') ?? undefined
  useBarPart('file', {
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
