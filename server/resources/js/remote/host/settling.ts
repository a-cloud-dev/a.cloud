const DRAWN_MS = 30

type Deps = { isIdle: () => boolean; ask: () => number; answered: () => number; later: (run: () => void, ms: number) => () => void }

export function createSettling({ isIdle, ask, answered, later }: Deps) {
  let asked: { cancel: () => void; seq: number | null } | null = null

  const drop = () => {
    asked?.cancel()
    asked = null
  }

  return {
    drop,
    start: () => {
      drop()
      const cancel = later(() => {
        if (isIdle()) asked = { cancel: () => {}, seq: ask() }
      }, DRAWN_MS)
      asked = { cancel, seq: null }
    },
    isBusy: () => !isIdle() || (asked !== null && (asked.seq === null || answered() < asked.seq)),
  }
}
