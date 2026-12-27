import type { PageManifest } from '@a-cloud/ui/manifest'
import { router } from '@inertiajs/react'
import type { Errors, GuestMessage, HostMessage, Json } from '@a-cloud/ui/protocol'
import { callPlugin } from '@/http/pluginCall'
import { readRemembered, writeRemembered } from '@/http/pluginState'
import type { Realm } from '../realm/realm.ts'
import { CALLS_PER_WINDOW, REMEMBERED_KEYS } from '../limits.ts'
import { pluginUrl } from './path.ts'
import { createPicks } from './picks.ts'
import { createPlaces } from './places.ts'
import { createUploads } from './uploads.ts'
import { createVisits, type Visit } from './visits.ts'
import { later } from '@/ui/timers'
import { createChanges } from './changes.ts'
import { createMoves } from './moves.ts'
import { createEditors } from './editors.ts'
import { createSurfaceRoutes } from './surfaceRoutes.ts'
import { applyCommit, emptyTree, keptTree, type Tree } from '@a-cloud/ui/check'
import { UI_LEVEL } from '@a-cloud/ui/contract'
import { inSandbox, type Load } from './load.ts'
import { inTurn } from './inTurn.ts'
import { lateFor } from './lateParts.ts'
import { within } from './rate.ts'
import { sessions } from './openSessions.ts'
import { staysOpen } from './renewal.ts'
import { createRunning } from './running.ts'
import { createGifts } from './gifts.ts'
import { createOverLimit } from './overLimit.ts'
import { createPresses } from './presses.ts'
import { headers, navigate } from './navigate.ts'
import { createSettling } from './settling.ts'
import { standingTree } from './standing.ts'
import { fileAddress, targets } from './pageFiles.ts'

type Told = Omit<PageManifest, 'name' | 'nav'> & { name: string; nav: (Omit<PageManifest['nav'][number], 'label'> & { label: string })[] }

export type PluginRef = Told & { id: string; bundle: string; digest: string; logo?: string | null; assets?: string | null; development?: string | null }
export type Shown = { view: string; data: Json; errors: Errors; locale: string; files?: Record<string, string> }
type State = { tree: Tree; ack: number; failure: string | null; visiting: boolean; standing: boolean }

const WRITING: ReadonlySet<string> = new Set(['change', 'commit'])

export function createSession(plugin: PluginRef, load: Load = inSandbox) {
  const listeners = new Set<() => void>()
  let state: State = { tree: emptyTree, ack: 0, failure: null, visiting: false, standing: false }
  let realm: Realm | null = null
  let ready = false
  let instance = 0
  let [sequence, typed, acts] = [0, 0, 0]
  let shown: Shown | null = null
  let calls: number[] = []
  let remembered: Record<string, Json> = {}
  let isAway = false
  const running = createRunning()
  let narrow = false
  const moves = createMoves({
    emit: (node, name, detail) => emit(node, name, detail),
    answered: () => state.ack,
    running: running.count,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  })

  const emit = (node: number, name: string, detail: Json): number => {
    sequence += 1
    if (name !== 'close') acts += 1
    if (WRITING.has(name)) typed = sequence
    visits.acted()
    gifts.acted(name)
    presses.acted(name, sequence)
    post({ t: 'event', i: instance, node, name, detail, seq: sequence })
    return sequence
  }

  const answeredBy = (over: () => boolean, errors: Errors) => {
    if (!over()) return
    moves.failed(errors)
    settling.start()
    set({})
  }

  const settling = createSettling({
    isIdle: () => running.isNone() && !visits.isWaiting(),
    ask: () => {
      sequence += 1
      post({ t: 'event', i: instance, node: 0, name: 'settled', detail: null, seq: sequence })
      return sequence
    },
    answered: () => state.ack,
    later,
  })

  const gifts = createGifts()
  const presses = createPresses()
  const surfaces = createSurfaceRoutes()
  const editors = createEditors()

  const set = (changes: Partial<State>) => {
    state = { ...state, ...changes }
    listeners.forEach((listener) => listener())
  }

  const overLimit = createOverLimit(plugin)
  const changes = createChanges((message) => realm?.post(message), later)
  const post = (message: HostMessage) => {
    if (ready) changes.say(message)
  }

  const stop = () => {
    realm?.destroy()
    realm = null
    running.drop()
    settling.drop()
    changes.drop()
    moves.drop()
    guest.drop()
    ready = false
    visits.drop()
    state = { ...state, visiting: false, ack: sequence }
  }

  const fail = (reason: string) => {
    console.warn(`plugin ${plugin.id}: ${reason}`)
    stop()
    set({ tree: emptyTree, failure: reason })
  }

  const own = (path: string) => pluginUrl(plugin.id, path, location.origin)

  const target = (path: string): string | null => {
    const url = own(path)
    if (url === null) fail(`visit outside of the plugin: ${path}`)
    return url
  }

  const visits = createVisits({
    start: (message) => {
      const over = running.begin()
      return navigate(target(message.path) ?? location.href, message, gifts.asked).then((errors) => {
        answeredBy(over, errors)
        return errors
      })
    },
    answer: (message, errors) => post({ t: 'visited', i: message.i, id: message.id, errors }),
    visiting: (is) => {
      if (!is) settling.start()
      set({ visiting: is })
    },
    fail: (reason) => fail(reason),
    now: () => performance.now(),
    later,
  })

  const visit = (message: Visit) => {
    if (isAway) return post({ t: 'visited', i: message.i, id: message.id, errors: { visit: 'away' } })
    if (target(message.path) !== null) visits.add(message)
  }

  const call = (message: Extract<GuestMessage, { t: 'call' }>) => {
    const url = target(message.path)
    if (url === null) return
    const recent = within(calls, CALLS_PER_WINDOW)
    if (!recent) return fail('too many calls')
    calls = recent
    const only: Record<string, string> = message.only ? { 'X-Plugin-Only': message.only.join(',') } : {}
    const over = running.begin()
    void editors.wordsFirst(plugin.id, message.method).then(() => callPlugin({ method: message.method, url, data: message.data, headers: { ...headers(message.files), ...only } })).then(({ value, errors }) => {
      post({ t: 'visited', i: message.i, id: message.id, errors, value })
      answeredBy(over, errors)
    })
  }

  const stored = () => `plugin:${plugin.id}:${shown?.view ?? ''}`

  const remember = (key: string, value: Json) => {
    const next = { ...remembered, [key]: value }
    if (Object.keys(next).length > REMEMBERED_KEYS) return fail('too much remembered state')
    remembered = next
    writeRemembered(stored(), next)
  }

  const mountRealm = () => {
    if (!shown) return
    remembered = readRemembered(stored())
    const { view, data, errors, locale } = shown
    post({ t: 'mount', i: instance, view, data, errors, locale, remembered, kit: UI_LEVEL, narrow })
  }

  const speaks = ({ i, node }: { i: number; node: number }) => i === instance || keptTree(state.tree).nodes.has(node)

  const receive = (message: GuestMessage) => {
    if (message.t === 'ready') {
      ready = true
      mountRealm()
    } else if (message.t === 'commit' && message.i === instance) {
      try {
        set({ tree: applyCommit(state.tree, message, (path) => own(path) !== null, 'lenient', overLimit), ack: Math.max(state.ack, message.ack), standing: false })
      } catch (cause) {
        fail(cause instanceof Error ? cause.message : String(cause))
      }
    } else if (message.t === 'visit' && (message.i === instance || message.kept)) {
      visit(message)
    } else if (message.t === 'call' && (message.i === instance || message.kept)) {
      call(message)
    } else if (message.t === 'remember' && message.i === instance) {
      remember(message.key, message.value)
    } else if (message.t === 'surface' && speaks(message)) {
      surfaces.send(message.node, message.type, message.data, presses.passedOn(state.ack))
    } else if (message.t === 'surfaceFocus' && speaks(message)) {
      surfaces.focus(message.node)
    } else if (message.t === 'flush' && speaks(message)) {
      void editors.flush(message.node).then((answer) => post({ t: 'visited', i: message.i, id: message.id, ...answer }))
    }
  }

  const guest = inTurn(receive, (message) => (message.t === 'commit' ? lateFor(message.nodes.map(([, type]) => type)) : undefined))

  const boot = () => {
    realm ??= load(plugin, { message: guest.say, fail })
  }

  return {
    plugin,
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    state: () => state,
    node: (id: number) => state.tree.nodes.get(id),
    link: own,
    uploads: createUploads(),
    picks: createPicks(),
    places: createPlaces(),
    follow: (href: string) => router.visit(href),
    pageFiles: () => shown?.files,
    surface: surfaces.attach,
    byFrame: presses.byFrame,
    editor: editors.attach,
    focusSurface: () => {
      for (const [id, node] of state.tree.nodes) if (node.type === 'Surface') return surfaces.focus(id)
    },
    stay: (away: boolean) => {
      isAway = away
    },
    sequence: () => sequence,
    acts: () => acts,
    typing: () => typed > state.ack,
    isBusy: settling.isBusy,
    narrowed: (next: boolean) => {
      if (next === narrow) return
      narrow = next
      post({ t: 'narrow', narrow })
    },
    mount: (next: Shown) => {
      shown = next
      instance += 1
      moves.drop()
      settling.drop()
      const tree = standingTree(state.tree)
      surfaces.clear((node) => tree.nodes.has(node))
      editors.turn((node) => tree.nodes.has(node))
      set({ tree, failure: null, standing: true })
      if (ready) mountRealm()
      else boot()
    },
    update: (next: Shown) => {
      if (shown === null || (shown.data === next.data && shown.errors === next.errors && shown.files === next.files)) return
      const before = targets(shown)
      shown = next
      post({ t: 'update', i: instance, data: next.data, errors: next.errors })
      if (targets(next) !== before) set({})
    },
    emit,
    moves,
    retry: () => {
      stop()
      instance += 1
      surfaces.clear()
      set({ tree: emptyTree, failure: null })
      boot()
    },
    close: () => {
      if (keptTree(state.tree) === emptyTree) return
      stop()
      instance += 1
      surfaces.clear()
      set({ tree: emptyTree, failure: null })
    },
    destroy: stop,
  }
}

export type Session = ReturnType<typeof createSession>
export { fileAddress, type Load }

export function sessionFor(plugin: PluginRef, load?: Load): Session {
  const existing = sessions.get(plugin.id)
  if (existing && staysOpen(existing, plugin)) return existing
  existing?.destroy()
  const created = createSession(plugin, load)
  sessions.set(plugin.id, created)
  return created
}
