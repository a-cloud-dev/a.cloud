import '../css/app.css'
import { createRoot } from 'react-dom/client'
import { applyCommit, emptyTree } from '@a-cloud/ui/check'
import { loadLocale, setLocale } from '@/i18n'
import { Notice } from '@/ui/Notice'
import { PageMain } from '@/ui/PageMain'
import { createMoves } from '@/remote/host/moves'
import { RemoteNode } from '@/remote/host/RemoteNode'
import { createSession, type Session } from '@/remote/host/session'
import { NavSlot } from '@/apps/NavSlot'
import { SideColumn } from '@/features/shell/SideColumn'
import { sheetsSettled } from '@/ui/dom/sheets'
import { useBarPart } from '@/ui/appBar'
import { CASES, type Case } from './elementCases'
import { GUIDE_CASES } from './guideCases'
import { KIT_CASES } from './kitCases'

const params = new URLSearchParams(window.location.search)
document.documentElement.dataset.theme = params.get('theme') === 'dark' ? 'dark' : 'light'
const locale = params.get('lang') === 'de' ? 'de' : 'en'
setLocale(locale)

const all: Record<string, Case> = { ...GUIDE_CASES, ...KIT_CASES, ...CASES }
const shown = all[params.get('case') ?? 'rows'] ?? { children: [], wires: [] }
const tree = applyCommit(emptyTree, { nodes: [[1, 'Page', { title: 'x' }, [], shown.children], ...shown.wires], roots: [1] }, () => true)
const real = createSession({ id: 'notes', name: 'Notes', icon: 'note', nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' })
const subscribe = () => () => true
const emit = () => 0
const state = { ...real.state(), tree }
const session: Session = { ...real, state: () => state, moves: createMoves({ emit, subscribe, answered: () => 0, running: () => 0 }), node: (id) => tree.nodes.get(id), pageFiles: () => undefined, subscribe, emit }

function Rail() {
  useBarPart('strip', true)
  return <SideColumn strip create={false} nav={<NavSlot />} />
}

const drawn = shown.children.map((id) => <RemoteNode key={id} session={session} id={id} />)

const calling = <Notice label="Incoming call" title="Mira Holt" text="is calling" actions={[{ id: 'accept', label: 'Accept', tone: 'primary' }]} onAction={() => undefined} />

await Promise.all([sheetsSettled(), loadLocale(locale)])

const root = document.getElementById('app')
if (root)
  createRoot(root).render(
    shown.notice ? (
      <div className="flex h-screen flex-col bg-background text-foreground">
        <PageMain>
          <div className="flex h-full flex-col overflow-auto">{drawn}</div>
        </PageMain>
        {calling}
      </div>
    ) : shown.rail ? (
      <div className="flex h-screen bg-background text-foreground">
        <Rail />
        {drawn}
      </div>
    ) : (
      <main className="flex min-w-0 flex-col gap-4 bg-background p-2 text-foreground">{drawn}</main>
    ),
  )
