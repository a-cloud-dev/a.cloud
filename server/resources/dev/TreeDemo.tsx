import { useState } from 'react'
import { later } from '@/ui/timers'
import { SortableTree, type SortableTreeLabels, type TreeMove, type TreeNode } from '@/ui/SortableTree'

export type Say = (name: string, value: unknown) => void

const TEXTS: Record<'en' | 'de', SortableTreeLabels> = {
  en: { tree: 'Pages', expand: 'Expand', collapse: 'Collapse', untitled: 'Untitled', addChild: 'Add child page', moveKeys: 'Shift and the arrow keys move a page' },
  de: { tree: 'Seiten', expand: 'Aufklappen', collapse: 'Zuklappen', untitled: 'Ohne Titel', addChild: 'Unterseite anlegen', moveKeys: 'Umschalt und die Pfeiltasten verschieben eine Seite' },
}

function start(isGerman: boolean): TreeNode[] {
  const name = (en: string, de: string) => (isGerman ? de : en)
  return [
    { key: 'home', parentKey: null, title: name('Welcome', 'Willkommen'), emoji: '🏠', hasChildren: true, href: '#home' },
    { key: 'first', parentKey: 'home', title: name('First steps', 'Erste Schritte'), hasChildren: false, href: '#first' },
    { key: 'rules', parentKey: 'home', title: name('House rules', 'Hausregeln'), emoji: '📏', hasChildren: true, href: '#rules' },
    { key: 'quiet', parentKey: 'rules', title: name('Quiet hours', 'Ruhezeiten'), hasChildren: false, href: '#quiet' },
    { key: 'team', parentKey: null, title: 'Team', emoji: '👥', hasChildren: true, href: '#team' },
    { key: 'draft', parentKey: null, title: '', muted: true, hasChildren: false, href: '#draft' },
    { key: 'archive', parentKey: null, title: name('Archive', 'Archiv'), hasChildren: false, href: '#archive' },
  ]
}

function moved(nodes: readonly TreeNode[], { key, parentKey, beforeKey }: TreeMove): TreeNode[] {
  const node = nodes.find((entry) => entry.key === key)
  if (!node) return [...nodes]
  const rest = nodes.filter((entry) => entry.key !== key)
  const at = rest.findIndex((entry) => entry.key === beforeKey)
  const next = [...rest.slice(0, at === -1 ? rest.length : at), { ...node, parentKey }, ...(at === -1 ? [] : rest.slice(at))]
  const parents = new Set(next.map((entry) => entry.parentKey))
  return next.map((entry) => ({ ...entry, hasChildren: parents.has(entry.key) || (entry.key === 'team' && entry.hasChildren) }))
}

export function TreeDemo({ isGerman, say }: { isGerman: boolean; say: Say }) {
  const [nodes, setNodes] = useState(() => start(isGerman))
  const [view, setView] = useState<{ open: readonly string[]; current: string }>({ open: ['home'], current: 'home' })
  return (
    <div className="max-w-xs">
      <SortableTree
        nodes={nodes}
        openKeys={view.open}
        currentKey={view.current}
        labels={TEXTS[isGerman ? 'de' : 'en']}
        onOpen={(current) => {
          say('open', current)
          setView((now) => ({ ...now, current }))
        }}
        onToggle={(key, open) => setView((now) => ({ ...now, open: open ? [...now.open, key] : now.open.filter((entry) => entry !== key) }))}
        onLoad={(key) => {
          say('load', key)
          later(() => setNodes((now) => [...now, { key: `${key}-people`, parentKey: key, title: isGerman ? 'Personen' : 'People', hasChildren: false }]), 150)
        }}
        onMove={(move) => {
          say('move', move)
          setNodes((now) => moved(now, move))
        }}
        onAdd={(parentKey) => say('add', parentKey)}
      />
    </div>
  )
}
