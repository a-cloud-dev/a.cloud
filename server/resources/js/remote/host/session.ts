import type { PageManifest } from '@a-cloud/ui/manifest'
import { router } from '@inertiajs/react'
import type { Errors, GuestMessage, HostMessage, Json } from '@a-cloud/ui/protocol'
import { callPlugin } from '@/http/pluginCall'
import { readRemembered, writeRemembered } from '@/http/pluginState'
import type { Realm } from '../realm/realm.ts'
import { CALLS_PER_WINDOW, REMEMBERED_KEYS, VISIT_WINDOW_MS } from '../limits.ts'
import { pluginUrl } from './path.ts'
import { createUploads } from './uploads.ts'
import { createVisits, type Visit } from './visits.ts'
import { asOwnVisit } from '@/ui/hooks/ownVisits'
import { later } from '@/ui/timers'
import { createMoves } from './moves.ts'
import { createEditors } from './editors.ts'
import { createSurfaceRoutes } from './surfaceRoutes.ts'
import { applyCommit, emptyTree, keptTree, type Tree } from '@a-cloud/ui/check'
import { UI_LEVEL } from '@a-cloud/ui/contract'
import { inSandbox, type Load } from './load.ts'
import { unsavedIn } from './kept.ts'
import { standingTree } from './standing.ts'
import { fileAddress, targets } from './pageFiles.ts'

type Told = Omit<PageManifest, 'name' | 'nav'> & { name: string; nav: (Omit<PageManifest['nav'][number], 'label'> & { label: string })[] }

export type PluginRef = Told & { id: string; bundle: string; digest: string; logo?: string | null; assets?: string | null }
export type Shown = { view: string; data: Json; errors: Errors; locale: string; files?: Record<string, string> }
export type State = { tree: Tree; ack: number; failure: string | null; visiting: boolean; standing: boolean }

const WRITING: ReadonlySet<string> = new Set(['change', 'commit'])

export function createSession(plugin: PluginRef, load: Load = inSandbox) {
  const listeners = new Set<() => void>()
  let state: State = { tree: emptyTree, ack: 0, failure: null, visiting: false, standing: false }
  let realm: Realm | null = null
  let ready = false
  let booting = false
  let instance = 0
  let [sequence, typed] = [0, 0]
  let shown: Shown | null = null
  let calls: number[] = []
  let remembered: Record<string, Json> = {}
  let isAway = false
  let running = 0
  let narrow = false
  const moves = createMoves({
    emit: (node, name, detail) => emit(node, name, detail),
    answered: () => state.ack,
    running: () => running,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  })

  const emit = (node: number, name: string, detail: Json): number => {
    sequence += 1
    if (WRITING.has(name)) typed = sequence
    visits.acted()
    post({ t: 'event', i: instance, node, name, detail, seq: sequence })
    return sequence
  }

  const answeredBy = (errors: Errors) => {
    running -= 1
    moves.failed(errors)
    set({})
  }
  const surfaces = createSurfaceRoutes()
  const editors = createEditors()

  const set = (changes: Partial<State>) => {
    state = { ...state, ...changes }
    listeners.forEach((listener) => listener())
  }

  const post = (message: HostMessage) => {
    if (ready) realm?.post(message)
  }

  const stop = () => {
    realm?.destroy()
    realm = null
    running = 0
    moves.drop()
    ready = false
    booting = false
    visits.drop()
    state = { ...state, visiting: false }
  }

  const fail = (reason: string) => {
    console.warn(`plugin ${plugin.id}: ${reason}`)
    stop()
    set({ tree: emptyTree, failure: reason })
  }

  const own = (path: string) => pluginUrl(plugin.id, path, location.origin)

  const headers = (files: string[] | undefined): Record<string, string> => (files?.length ? { 'X-Plugin-Files': files.join(',') } : {})

  const navigate = (url: string, { method, data, only, files, background }: Extract<GuestMessage, { t: 'visit' }>): Promise<Errors> =>
    new Promise((resolve) => {
      let errors: Errors = {}
      asOwnVisit(() => router.visit(url, {
        method,
        data,
        headers: headers(files),
        only: only ? [...only.map((name) => `data.${name}`), 'errors'] : [],
        async: background ?? false,
        showProgress: !background,
        preserveState: true,
        preserveScroll: true,
        onError: (failures) => {
          errors = failures
        },
        onFinish: () => resolve(errors),
      }))
    })

  const within = (times: number[], limit: number): number[] | null => {
    const now = performance.now()
    const recent = [...times.filter((at) => now - at < VISIT_WINDOW_MS), now]
    return recent.length > limit ? null : recent
  }

  const target = (path: string): string | null => {
    const url = own(path)
    if (url === null) fail(`visit outside of the plugin: ${path}`)
    return url
  }

  const visits = createVisits({
    start: (message) => {
      running += 1
      return navigate(target(message.path) ?? location.href, message).then((errors) => {
        answeredBy(errors)
        return errors
      })
    },
    answer: (message, errors) => post({ t: 'visited', i: message.i, id: message.id, errors }),
    visiting: (is) => set({ visiting: is }),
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
    running += 1
    void editors.wordsFirst(plugin.id, message.method).then(() => callPlugin({ method: message.method, url, data: message.data, headers: { ...headers(message.files), ...only } })).then(({ value, errors }) => {
      post({ t: 'visited', i: message.i, id: message.id, errors, value })
      answeredBy(errors)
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
        set({ tree: applyCommit(state.tree, message, (path) => own(path) !== null), ack: message.ack, standing: false })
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
      surfaces.send(message.node, message.type, message.data)
    } else if (message.t === 'surfaceFocus' && speaks(message)) {
      surfaces.focus(message.node)
    } else if (message.t === 'flush' && speaks(message)) {
      void editors.flush(message.node).then((answer) => post({ t: 'visited', i: message.i, id: message.id, ...answer }))
    }
  }

  const boot = () => {
    if (realm || booting) return
    booting = true
    load(plugin).then(
      (start) => {
        if (!booting) return
        booting = false
        realm = start({ message: receive, fail })
      },
      (cause: unknown) => fail(cause instanceof Error ? cause.message : String(cause)),
    )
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
    follow: (href: string) => router.visit(href),
    pageFiles: () => shown?.files,
    surface: surfaces.attach,
    editor: editors.attach,
    focusSurface: () => {
      for (const [id, node] of state.tree.nodes) if (node.type === 'Surface') return surfaces.focus(id)
    },
    stay: (away: boolean) => {
      isAway = away
    },
    sequence: () => sequence,
    typing: () => typed > state.ack,
    narrowed: (next: boolean) => {
      if (next === narrow) return
      narrow = next
      post({ t: 'narrow', narrow })
    },
    mount: (next: Shown) => {
      shown = next
      instance += 1
      moves.drop()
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

const sessions = new Map<string, Session>()

export function sessionFor(plugin: PluginRef, load?: Load): Session {
  const existing = sessions.get(plugin.id)
  if (existing && ((existing.plugin.digest === plugin.digest && existing.plugin.assets === plugin.assets) || unsavedIn(existing.state().tree))) return existing
  existing?.destroy()
  const created = createSession(plugin, load)
  sessions.set(plugin.id, created)
  return created
}
