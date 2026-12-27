const ADDRESS = '/news/stream'
const NAME = 'acloud.news'
const RETRY_MS = [1_000, 5_000, 30_000]
const ASK_AT_LEAST_MS = 1_000
const ASK_SPREAD_MS = 4_000

export const ALL_NUMBERS = '*'
export const CAUGHT_UP = '+'
export const NEW_EDITION = '!'

type Heard = (app: string | null) => void
type Said = 'ask' | { app: string | null } | { up: boolean }

type Deps = {
  later: (run: () => void, ms: number) => () => void
  alsoWhenHidden: () => boolean
  live: (isUp: boolean) => void
}

type Told = { badge: (app: string) => void; news: () => void; numbers: () => void; edition: (app: string) => void; connected: () => void; lost: () => void }

function stream(told: Told, later: Deps['later']): () => void {
  let cancel = () => {}
  let failed = 0
  let source: EventSource
  const open = () => {
    source = new EventSource(ADDRESS)
    source.addEventListener('hello', () => {
      failed = 0
      told.connected()
    })
    source.addEventListener('news', told.news)
    source.addEventListener('badge', (event: MessageEvent<string>) => told.badge(event.data))
    source.addEventListener('numbers', told.numbers)
    source.addEventListener('edition', (event: MessageEvent<string>) => told.edition(event.data))
    source.addEventListener('gone', () => {
      source.close()
      told.lost()
    })
    source.onerror = () => {
      source.close()
      told.lost()
      cancel = later(open, RETRY_MS[failed] ?? RETRY_MS.at(-1) ?? 0)
      failed += 1
    }
  }
  open()
  return () => {
    cancel()
    source.close()
  }
}

export function followNews(heard: Heard, { later, alsoWhenHidden, live }: Deps): () => void {
  const listens = () => document.visibilityState !== 'hidden' || alsoWhenHidden()
  if (!navigator.locks || typeof BroadcastChannel === 'undefined' || typeof EventSource === 'undefined') return () => {}
  const channel = new BroadcastChannel(NAME)
  const say = (said: Said) => channel.postMessage(said)
  let leave: (() => void) | null = null
  let isFirst = true
  let isUp: boolean | null = null
  let cancelAsking: (() => void) | null = null
  const askOnce = () => {
    cancelAsking ??= later(() => {
      cancelAsking = null
      if (listens()) heard(ALL_NUMBERS)
    }, ASK_AT_LEAST_MS + Math.random() * ASK_SPREAD_MS)
  }
  const here = (app: string | null) => {
    if (app === ALL_NUMBERS) askOnce()
    else if (listens()) heard(app)
  }
  const tell = (app: string | null) => {
    say({ app })
    here(app)
  }
  const stands = (up: boolean | null) => {
    isUp = up
    say({ up: up === true })
    live(up === true)
  }
  const told: Told = {
    badge: tell,
    news: () => tell(null),
    numbers: () => tell(ALL_NUMBERS),
    edition: (app) => tell(`${NEW_EDITION}${app}`),
    connected: () => {
      stands(true)
      if (!isFirst) tell(CAUGHT_UP)
      isFirst = false
    },
    lost: () => {
      isFirst = false
      stands(false)
    },
  }
  const join = () => {
    const abort = new AbortController()
    let release = () => {}
    void navigator.locks
      .request(NAME, { signal: abort.signal }, () => {
        const stop = stream(told, later)
        return new Promise<void>((done) => {
          release = () => {
            stop()
            done()
          }
        })
      })
      .catch(() => undefined)
    leave = () => {
      abort.abort()
      release()
      if (isUp !== null) stands(null)
      leave = null
    }
  }
  const settle = () => {
    if (!listens()) {
      isFirst = false
      return leave?.()
    }
    if (leave) return
    join()
    if (document.visibilityState !== 'hidden') heard(CAUGHT_UP)
  }
  channel.onmessage = ({ data }: MessageEvent<Said>) => {
    if (data === 'ask') {
      if (isUp !== null) say({ up: isUp })
    } else if ('up' in data) {
      isFirst = false
      live(data.up)
    } else here(data.app)
  }
  document.addEventListener('visibilitychange', settle)
  say('ask')
  if (listens()) join()
  return () => {
    document.removeEventListener('visibilitychange', settle)
    cancelAsking?.()
    cancelAsking?.()
    leave?.()
    channel.close()
  }
}
