import type { HostMessage } from '@a-cloud/ui/protocol'

const FRAME_MS = 16
const TYPED: ReadonlySet<string> = new Set(['change', 'searchchange'])

type Later = (run: () => void, ms: number) => () => void
type Change = Extract<HostMessage, { t: 'event' }>

const isChange = (message: HostMessage): message is Change => message.t === 'event' && TYPED.has(message.name)

export function createChanges(send: (message: HostMessage) => void, later: Later) {
  let waiting: Change | null = null
  let closing: (() => void) | null = null

  const flush = () => {
    const change = waiting
    waiting = null
    if (change) send(change)
  }

  const open = () => {
    closing = later(() => {
      closing = null
      if (waiting === null) return
      flush()
      open()
    }, FRAME_MS)
  }

  return {
    say: (message: HostMessage) => {
      const isNewer = isChange(message) && waiting?.node === message.node && waiting.name === message.name
      if (!isNewer) flush()
      if (!isChange(message)) return send(message)
      if (closing !== null) {
        waiting = message
        return
      }
      send(message)
      open()
    },
    drop: () => {
      closing?.()
      closing = null
      waiting = null
    },
  }
}
