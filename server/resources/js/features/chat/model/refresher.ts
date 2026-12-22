export type RefreshRequest = { onCancelToken: (token: { cancel: () => void }) => void; onFinish: () => void }

export type Refresher = { refresh: () => void; hold: (visit: string) => void; release: (visit: string) => void; reset: () => void }

export function refresher(send: (request: RefreshRequest) => void): Refresher {
  let holder: string | null = null
  let running = false
  let due = false
  let cancel: (() => void) | null = null

  const refresh = () => {
    if (holder !== null || running) {
      due = true
      return
    }
    due = false
    running = true
    send({
      onCancelToken: (token) => {
        cancel = token.cancel
      },
      onFinish: () => {
        running = false
        cancel = null
        if (due) refresh()
      },
    })
  }

  return {
    refresh,
    hold: (visit) => {
      holder = visit
      if (!running) return
      due = true
      cancel?.()
    },
    release: (visit) => {
      if (holder !== visit) return
      holder = null
      if (due) refresh()
    },
    reset: () => {
      holder = null
      due = false
    },
  }
}
