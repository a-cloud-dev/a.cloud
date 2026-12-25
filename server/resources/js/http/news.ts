const ADDRESS = '/news/stream'
const NAME = 'acloud.news'
const RETRY_MS = [1_000, 5_000, 30_000]
const ASK_AT_LEAST_MS = 1_000
const ASK_SPREAD_MS = 4_000

export const ALL_NUMBERS = '*'
export const CAUGHT_UP = '+'

type Heard = (app: string | null) => void

type Deps = {
  later: (run: () => void, ms: number) => () => void
  alsoWhenHidden: () => boolean
}

function stream(heard: Heard, later: Deps['later']): () => void {
  let cancel = () => {}
  let failed = 0
  let source: EventSource
  const open = () => {
    source = new EventSource(ADDRESS)
    source.addEventListener('hello', () => {
      failed = 0
      heard(CAUGHT_UP)
    })
    source.addEventListener('news', () => heard(null))
    source.addEventListener('badge', (event: MessageEvent<string>) => heard(event.data))
    source.addEventListener('numbers', () => heard(ALL_NUMBERS))
    source.addEventListener('gone', () => source.close())
    source.onerror = () => {
      source.close()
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

export function followNews(heard: Heard, { later, alsoWhenHidden }: Deps): () => void {
  const listens = () => document.visibilityState !== 'hidden' || alsoWhenHidden()
  if (!navigator.locks || typeof BroadcastChannel === 'undefined' || typeof EventSource === 'undefined') return () => {}
  const channel = new BroadcastChannel(NAME)
  let leave: (() => void) | null = null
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
    channel.postMessage(app)
    here(app)
  }
  const join = () => {
    const abort = new AbortController()
    let release = () => {}
    void navigator.locks
      .request(NAME, { signal: abort.signal }, () => {
        const stop = stream(tell, later)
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
      leave = null
    }
  }
  const settle = () => {
    if (!listens()) return leave?.()
    if (leave) return
    join()
    if (document.visibilityState !== 'hidden') heard(CAUGHT_UP)
  }
  channel.onmessage = (event: MessageEvent<string | null>) => here(event.data)
  document.addEventListener('visibilitychange', settle)
  if (listens()) join()
  return () => {
    document.removeEventListener('visibilitychange', settle)
    cancelAsking?.()
    leave?.()
    channel.close()
  }
}
