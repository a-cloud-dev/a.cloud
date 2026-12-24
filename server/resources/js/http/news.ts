const ADDRESS = '/news/stream'
const NAME = 'acloud.news'
const RETRY_MS = [1_000, 5_000, 30_000]

type Deps = {
  later: (run: () => void, ms: number) => () => void
  alsoWhenHidden: () => boolean
}

function stream(heard: () => void, later: Deps['later']): () => void {
  let cancel = () => {}
  let failed = 0
  let source: EventSource
  const open = () => {
    source = new EventSource(ADDRESS)
    source.addEventListener('hello', () => {
      failed = 0
      heard()
    })
    source.addEventListener('news', heard)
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

export function followNews(heard: () => void, { later, alsoWhenHidden }: Deps): () => void {
  const listens = () => document.visibilityState !== 'hidden' || alsoWhenHidden()
  if (!navigator.locks || typeof BroadcastChannel === 'undefined' || typeof EventSource === 'undefined') return () => {}
  const channel = new BroadcastChannel(NAME)
  let leave: (() => void) | null = null
  const here = () => {
    if (listens()) heard()
  }
  const tell = () => {
    channel.postMessage(null)
    here()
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
    if (document.visibilityState !== 'hidden') heard()
  }
  channel.onmessage = here
  document.addEventListener('visibilitychange', settle)
  if (listens()) join()
  return () => {
    document.removeEventListener('visibilitychange', settle)
    leave?.()
    channel.close()
  }
}
