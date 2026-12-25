import { use } from 'react'
import * as v from 'valibot'
import { MoreHorizontalIcon } from 'lucide-react'
import { IconButton } from '@/ui/Button'
import { Menu, type MenuEntry } from '@/ui/Menu'
import { contract, type PropsOf } from '@a-cloud/ui/contract'
import { useWhenChanged } from '@/ui/hooks/useWhenChanged'
import { useT } from '@/i18n'
import { readStored, useStoredValue, writeStored } from '@/ui/hooks/useStoredValue'
import { Empty } from '@/ui/Empty'
import { PLUGIN_ICON_GLYPHS } from '@/ui/pluginIcons'
import { SortableTree } from '@/ui/SortableTree'
import { PageTitleField, TitleField } from '@/ui/TitleField'
import { OwnHeading } from './named.ts'
import { useDraft } from './draft.ts'
import { sends, useMoved, type PartProps } from './part.ts'

export function RemoteTitleField({ session, node }: PartProps<'TitleField'>) {
  const { id, props, events } = node
  const t = useT()
  const changes = events.includes('change')
  const commits = events.includes('commit')
  const [value, change] = useDraft(session, id, props.value, changes || commits, changes ? 'change' : 'commit', changes ? 'typed' : 'committed')
  const Shown = use(OwnHeading) ? PageTitleField : TitleField
  return (
    <Shown
      label={props.label}
      value={value}
      placeholder={props.placeholder}
      readOnly={props.readOnly || (!changes && !commits)}
      mark={props.mark}
      markLabel={t('plugin.title.mark')}
      onMark={sends(session, node)('mark')}
      autoFocus={props.autoFocus}
      onChange={changes ? change : undefined}
      onCommit={commits ? (next) => (changes ? void session.emit(id, 'commit', next) : change(next)) : undefined}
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

function wayTo(nodes: Branch[], key: string | undefined): string[] {
  const parents = new Map(nodes.map((node) => [node.key, node.parent]))
  const way = new Set<string>()
  let at = key === undefined ? undefined : parents.get(key)
  while (at !== undefined && !way.has(at)) {
    way.add(at)
    at = parents.get(at)
  }
  return [...way]
}
type Move = { key: string; parent: string | null; before: string | null }

export function movedBranches(nodes: readonly Branch[], move: Move): readonly Branch[] {
  const node = nodes.find((each) => each.key === move.key)
  if (!node) return nodes
  const rest = nodes.filter((each) => each !== node)
  const at = move.before === null ? -1 : rest.findIndex((each) => each.key === move.before)
  const placed = { ...node, parent: move.parent ?? undefined }
  return at < 0 ? [...rest, placed] : [...rest.slice(0, at), placed, ...rest.slice(at)]
}

export function RemoteTree({ session, node: tree }: PartProps<'Tree'>) {
  const { id, props, events } = tree
  const on = sends(session, tree)
  const t = useT()
  const [open, toggle] = useOpenBranches(`plugin:${session.plugin.id}:tree:${props.label}`)
  useWhenChanged([props.current ?? '', ...wayTo(props.nodes, props.current)].join('\n'), (shown) => {
    for (const branch of branches(shown).filter((entry) => entry !== props.current)) toggle(branch, true)
  })
  const listens = (name: string) => events.includes(name)
  const [held, move] = useMoved<typeof tree, Branch>(session, tree, {
    items: (now) => now.props.nodes,
    order: ({ key, parent }) => [key, parent],
    apply: (now, detail) => (v.is(contract.Tree.events.move, detail) ? movedBranches(now, detail) : now),
  })
  if (props.nodes.length === 0 && props.empty) return <Empty layout="note" title={props.empty} />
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
      onLoad={on('load', (key: string) => key)}
      onMove={listens('move') ? (next) => move({ key: next.key, parent: next.parentKey, before: next.beforeKey }) : undefined}
      onAdd={on('add', (key: string) => key)}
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
