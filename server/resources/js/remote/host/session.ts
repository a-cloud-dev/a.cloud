import type { PluginRef } from './pluginRef.ts'
import { router } from '@inertiajs/react'
import type { Errors, GuestMessage, HostMessage, Json } from '@a-cloud/ui/protocol'
import type { Realm } from '../realm/realm.ts'
import { pluginUrl } from './path.ts'
import { createPicks } from './picks.ts'
import { createPlaces } from './places.ts'
import { createUploads } from './uploads.ts'
import { createVisits, type Visit } from './visits.ts'
import { later } from '@/ui/timers'
import { createChanges } from './changes.ts'
import { createMoves } from './moves.ts'
import { createRequests } from './requests.ts'
import { createDepartures } from './departures.ts'
import { createEditors } from './editors.ts'
import { createMemory } from './memory.ts'
import { hushed, secretsIn, withoutSecrets } from './secrets.ts'
import { bringIntoSight, placeOf } from '@/ui/dom/bringIntoSight'
import { createSurfaceRoutes } from './surfaceRoutes.ts'
import { applyCommit, emptyTree, keptTree, type Tree } from '@a-cloud/ui/check'
import { UI_LEVEL } from '@a-cloud/ui/contract'
import { inSandbox, type Load } from './load.ts'
import { inTurn } from './inTurn.ts'
import { lateFor } from './lateParts.ts'
import { createRunning } from './running.ts'
import { createGifts } from './gifts.ts'
import { windowIds } from './kept.ts'
import { createOverLimit } from './overLimit.ts'
import { createPresses } from './presses.ts'
import { createBegun } from './begun.ts'
import { navigate } from './navigate.ts'
import { createSettling } from './settling.ts'
import { standingTree } from './standing.ts'
import { fileAddress, targets } from './pageFiles.ts'

export type Shown = { view: string; data: Json; errors: Errors; locale: string; files?: Record<string, string> }
type State = { tree: Tree; ack: number; failure: string | null; visiting: boolean; standing: boolean }

const WRITING: ReadonlySet<string> = new Set(['change', 'commit'])

export function createSession(plugin: PluginRef, load: Load = inSandbox) {
  const listeners = new Set<() => void>()
  let state: State = { tree: emptyTree, ack: 0, failure: null, visiting: false, standing: false }
  let realm: Realm | null = null
  let [ready, isAway, narrow] = [false, false, false]
  let [instance, sequence, typed, acts] = [0, 0, 0, 0]
  let shown: Shown | null = null
  const running = createRunning()
  const subscribe = (listener: () => void) => {
    listeners.add(listener)
    return () => listeners.delete(listener)
  }
  const moves = createMoves({
    emit: (node, name, detail) => emit(node, name, detail),
    answered: () => state.ack,
    running: running.count,
    subscribe,
  })

  const emit = (node: number, name: string, detail: Json): number => {
    sequence += 1
    if (name !== 'close') acts += 1
    if (WRITING.has(name)) typed = sequence
    visits.acted()
    gifts.acted(name)
    presses.acted(name, sequence)
    begun.acted({ name, seq: sequence, node, tree: state.tree })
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
  const departures = createDepartures()
  const memory = createMemory(plugin.id)

  const set = (changes: Partial<State>) => {
    state = { ...state, ...changes }
    listeners.forEach((listener) => listener())
  }

  const overLimit = createOverLimit(plugin)
  const begun = createBegun(plugin.id, { changed: () => set({}), windows: () => windowIds(state.tree), close: (window) => void emit(window, 'close', null) })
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

  const fail = (said: string) => {
    const reason = hushed(said, secretsIn(state.tree))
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

  const answer = ({ i, id }: Visit, errors: Errors) => post({ t: 'visited', i, id, errors })

  const visits = createVisits({
    start: (message) => {
      const over = running.begin()
      const url = target(message.path) ?? location.href
      const mark = presses.mark(message.method)
      return begun.sending(message, (given) => navigate(url, given, mark, gifts.asked)).then((errors) => {
        answeredBy(over, errors)
        return errors
      })
    },
    answer,
    visiting: (is) => {
      if (!is) settling.start()
      set({ visiting: is })
    },
    fail: (reason) => fail(reason),
    now: () => performance.now(),
    later,
  })

  const visit = (message: Visit) => {
    if (isAway) return answer(message, { visit: 'away' })
    if (message.method === 'get' && !message.background) begun.leading()
    if (target(message.path) === null) return
    departures.ask(message.asks, () => visits.add(message), (errors) => answer(message, errors))
  }

  const call = createRequests({
    plugin: plugin.id,
    target,
    mark: presses.mark,
    begin: running.begin,
    wordsFirst: editors.wordsFirst,
    fail,
    sending: (given, send) => begun.sending(given, send),
    answer: ({ i, id }, over, { value, errors }) => {
      post({ t: 'visited', i, id, errors, value })
      answeredBy(over, errors)
    },
  })

  const remember = (key: string, value: Json) => {
    if (!memory.keep(shown?.view ?? '', key, withoutSecrets(value, secretsIn(state.tree)), begun.isPassing())) fail('too much remembered state')
  }

  const mountRealm = () => {
    if (!shown || begun.isComing()) return
    const { view, data, errors, locale } = shown
    post({ t: 'mount', i: instance, view, data, errors, locale, remembered: memory.open(view), kit: UI_LEVEL, narrow, ...begun.given() })
  }

  const speaks = ({ i, node }: { i: number; node: number }) => i === instance || keptTree(state.tree).nodes.has(node)

  const receive = (message: GuestMessage) => {
    if (message.t === 'ready') {
      ready = true
      mountRealm()
    } else if (message.t === 'commit' && message.i === instance) {
      try {
        set({ tree: applyCommit(state.tree, message, (path) => own(path) !== null, 'lenient', overLimit), ack: Math.max(state.ack, message.ack), standing: false })
        begun.drawn(state.tree, { ack: state.ack, isIdle: !settling.isBusy() })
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
    } else if (message.t === 'show' && speaks(message)) {
      bringIntoSight(placeOf(plugin.id, message.node))
    } else if (message.t === 'flush' && speaks(message)) {
      void editors.flush(message.node).then((answer) => post({ t: 'visited', i: message.i, id: message.id, ...answer }))
    }
  }

  const guest = inTurn(receive, (message) => (message.t === 'commit' ? lateFor(message.nodes.map(([, type]) => type)) : undefined))

  const boot = () => void (realm ??= load(plugin, { message: guest.say, fail }))

  const empty = () => {
    stop()
    instance += 1
    surfaces.clear()
    set({ tree: emptyTree, failure: null })
  }

  const mount = (next: Shown) => {
    shown = next
    instance += 1
    moves.drop()
    settling.drop()
    const tree = standingTree(state.tree)
    surfaces.clear((node) => tree.nodes.has(node))
    editors.turn((node) => tree.nodes.has(node))
    set({ tree, failure: null, standing: true })
    const show = () => (ready ? mountRealm() : boot())
    begun.mounted(show)
    show()
  }

  return {
    plugin,
    subscribe,
    state: () => state,
    node: (id: number) => state.tree.nodes.get(id),
    link: own,
    uploads: createUploads(),
    picks: createPicks(),
    places: createPlaces(),
    follow: (href: string) => router.visit(href),
    pageFiles: () => shown?.files,
    surface: surfaces.attach,
    ...{ byFrame: presses.byFrame, isPressed: presses.isFresh },
    editor: editors.attach,
    departures,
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
    mount,
    update: (next: Shown) => {
      if (shown && realm === null && state.failure === null) return mount(next)
      if (shown === null || (shown.data === next.data && shown.errors === next.errors && shown.files === next.files)) return
      const before = targets(shown)
      shown = next
      post({ t: 'update', i: instance, data: next.data, errors: next.errors })
      if (targets(next) !== before) set({})
    },
    emit,
    moves,
    begun,
    retry: () => {
      empty()
      boot()
    },
    close: () => void (keptTree(state.tree) !== emptyTree && empty()),
    left: () => (memory.forget(), begun.left() && empty()),
    endBegun: () => (memory.forget(), begun.end(), empty()),
    destroy: stop,
  }
}

export type Session = ReturnType<typeof createSession>

export { fileAddress, type Load, type PluginRef }
