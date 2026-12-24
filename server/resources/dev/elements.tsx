import '../css/app.css'
import { createRoot } from 'react-dom/client'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import { setLocale } from '@/i18n'
import { createMoves } from '@/remote/host/moves'
import { RemoteNode } from '@/remote/host/RemoteNode'
import { createSession, type Session } from '@/remote/host/session'
import { CASES } from './elementCases'

const params = new URLSearchParams(window.location.search)
document.documentElement.dataset.theme = params.get('theme') === 'dark' ? 'dark' : 'light'
setLocale('en')

const shown = CASES[params.get('case') ?? 'rows'] ?? { children: [], wires: [] }
const tree = applyCommit(emptyTree, { nodes: [[1, 'Page', { title: 'x' }, [], shown.children], ...shown.wires], roots: [1] }, () => true)
const real = createSession({ id: 'notes', name: 'Notes', icon: 'note', nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' })
const subscribe = () => () => true
const emit = () => 0
const state = { ...real.state(), tree }
const session: Session = { ...real, state: () => state, moves: createMoves({ emit, subscribe, answered: () => 0, running: () => 0 }), node: (id) => tree.nodes.get(id), pageFiles: () => undefined, subscribe, emit }

const root = document.getElementById('app')
if (root)
  createRoot(root).render(
    <main className="flex min-w-0 flex-col gap-4 bg-background p-2 text-foreground">
      {shown.children.map((id) => (
        <RemoteNode key={id} session={session} id={id} />
      ))}
    </main>,
  )
