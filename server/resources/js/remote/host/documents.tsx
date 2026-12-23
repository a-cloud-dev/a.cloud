import * as v from 'valibot'
import { MoreHorizontalIcon } from 'lucide-react'
import { IconButton } from '@/ui/Button'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useMoves } from './useMoves.ts'
import { useT } from '@/i18n'
import { readStored, useStoredValue, writeStored } from '@/ui/hooks/useStoredValue'
import { Empty } from '@/ui/Empty'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { SortableTree } from '@/ui/SortableTree'
import { TitleField } from '@/ui/TitleField'
import { useDraft } from './draft.ts'
import type { Session } from './session.ts'

type Bound<K extends 'TitleField' | 'Tree'> = { session: Session; id: number; props: PropsOf<K>; events: readonly string[] }

export function RemoteTitleField({ session, id, props, events }: Bound<'TitleField'>) {
  const changes = events.includes('change')
  const [value, change] = useDraft(session, id, props.value, changes)
  return (
    <TitleField
      label={props.label}
      value={value}
      placeholder={props.placeholder}
      readOnly={props.readOnly || (!changes && !events.includes('commit'))}
      autoFocus={props.autoFocus}
      onChange={changes ? change : undefined}
      onCommit={events.includes('commit') ? (next) => void session.emit(id, 'commit', next) : undefined}
    />
  )
}

const branches = (kept: string): string[] => kept.split('\n').filter((entry) => entry !== '')

function useOpenBranches(key: string): [readonly string[], (branch: string, open: boolean) => void] {
  const open = branches(useStoredValue(key, ''))
  const toggle = (branch: string, isOpen: boolean) => {
    const rest = branches(readStored(key) ?? '').filter((entry) => entry !== branch)
    writeStored(key, (isOpen ? [...rest, branch] : rest).join('\n'))
  }
  return [open, toggle]
}

type Branch = PropsOf<'Tree'>['nodes'][number]
type Move = { key: string; parent: string | null; before: string | null }

export function movedBranches(nodes: Branch[], move: Move): Branch[] {
  const node = nodes.find((each) => each.key === move.key)
  if (!node) return nodes
  const rest = nodes.filter((each) => each !== node)
  const at = move.before === null ? -1 : rest.findIndex((each) => each.key === move.before)
  const placed = { ...node, parent: move.parent ?? undefined }
  return at < 0 ? [...rest, placed] : [...rest.slice(0, at), placed, ...rest.slice(at)]
}

export function RemoteTree({ session, id, props, events }: Bound<'Tree'>) {
  const t = useT()
  const [open, toggle] = useOpenBranches(`plugin:${session.plugin.id}:tree:${props.label}`)
  const listens = (name: string) => events.includes(name)
  const order = () => {
    const now = session.node(id)
    return JSON.stringify(now?.type === 'Tree' ? now.props.nodes.map((node) => [node.key, node.parent]) : [])
  }
  const [sent, move] = useMoves(session, id, `tree:${id}`, order)
  const moves = sent.filter((detail) => v.is(contract.Tree.events.move, detail))
  if (props.nodes.length === 0 && props.empty) return <Empty layout="note" title={props.empty} />
  const held = moves.reduce(movedBranches, props.nodes)
  const parents = new Set(held.map((node) => node.parent))
  const nodes = held.map((node) => ({
    key: node.key,
    parentKey: node.parent ?? null,
    title: node.title,
    hasChildren: node.children === true || parents.has(node.key),
    emoji: node.mark,
    icon: node.mark === undefined && node.icon ? PLUGIN_ICON_GLYPHS[node.icon] : undefined,
    muted: node.muted,
    href: node.to === undefined ? undefined : (session.link(node.to) ?? undefined),
  }))
  return (
    <SortableTree
      nodes={nodes}
      openKeys={open}
      currentKey={props.current ?? null}
      labels={{ tree: props.label, expand: t('plugin.tree.expand'), collapse: t('plugin.tree.collapse'), untitled: t('plugin.tree.untitled'), addChild: t('plugin.tree.add'), moveKeys: t('plugin.tree.moveKeys') }}
      onOpen={(key) => {
        const href = nodes.find((node) => node.key === key)?.href
        if (listens('open')) void session.emit(id, 'open', key)
        else if (href) session.follow(href)
      }}
      onToggle={toggle}
      onLoad={listens('load') ? (key) => void session.emit(id, 'load', key) : undefined}
      onMove={listens('move') ? (next) => move({ key: next.key, parent: next.parentKey, before: next.beforeKey }) : undefined}
      onAdd={listens('add') ? (key) => void session.emit(id, 'add', key) : undefined}
      menu={(node, isReachable) => {
        const actions = props.nodes.find((entry) => entry.key === node.key)?.actions
        if (!actions?.length || !listens('action')) return null
        const entries = actions.map<MenuEntry>((action) => ({
          id: action.id,
          label: action.label,
          icon: PLUGIN_ICON_GLYPHS[action.icon],
          danger: action.danger,
          disabled: action.disabled,
          onSelect: () => void session.emit(id, 'action', { key: node.key, action: action.id }),
        }))
        return <Menu trigger={<IconButton small tip={false} tabIndex={isReachable ? 0 : -1} icon={MoreHorizontalIcon} label={t('plugin.tree.more', { title: node.title })} />} entries={entries} />
      }}
    />
  )
}
