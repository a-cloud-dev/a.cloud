import * as v from 'valibot'

export type Watching = { url: string; key: string }

export type Reload = (only: readonly string[] | null) => Promise<void>

const again = v.pipe(v.string(), v.parseJson(), v.object({ only: v.array(v.string()) }))
type Later = (run: () => void, ms: number) => () => void

const RETRY_MS = 5000

export function follow(address: () => string | undefined, load: Reload, later: Later): () => void {
  let source: EventSource | null = null
  let cancelRetry = () => {}
  let waiting: Set<string> | 'all' | null = null
  let isLoading = false
  let isDone = false
  const next = () => {
    if (isLoading || isDone || waiting === null) return
    const only = waiting === 'all' ? null : [...waiting]
    waiting = null
    isLoading = true
    void load(only).finally(() => {
      isLoading = false
      next()
    })
  }
  const gather = (only: readonly string[]) => {
    waiting = waiting === 'all' || only.length === 0 ? 'all' : new Set([...(waiting ?? []), ...only])
    next()
  }
  const open = () => {
    const url = address()
    if (isDone || url === undefined) return
    const opened = new EventSource(url)
    source = opened
    opened.onmessage = (event: MessageEvent<unknown>) => {
      const read = v.safeParse(again, event.data)
      if (read.success) gather(read.output.only)
    }
    opened.onerror = () => {
      if (opened.readyState !== EventSource.CLOSED || isDone) return
      cancelRetry = later(() => {
        void load(null).finally(open)
      }, RETRY_MS)
    }
  }
  open()
  return () => {
    isDone = true
    source?.close()
    cancelRetry()
  }
}
