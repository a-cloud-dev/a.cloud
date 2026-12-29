import { ASK_AGAIN_MS } from '../limits.ts'

const PRESSES: ReadonlySet<string> = new Set(['press', 'choose', 'action', 'second', 'command', 'submit', 'file', 'back', 'title'])

export const isPress = (name: string): boolean => PRESSES.has(name) && navigator.userActivation?.isActive === true

export function createPresses() {
  let last: { sequence: number; at: number } | null = null
  let isByFrame = false
  return {
    acted: (name: string, sequence: number) => {
      if (!isByFrame && isPress(name)) last = { sequence, at: performance.now() }
    },
    byFrame: (run: () => void) => {
      isByFrame = true
      try {
        run()
      } finally {
        isByFrame = false
      }
    },
    isFresh: (): boolean => last !== null && performance.now() - last.at <= ASK_AGAIN_MS,
    passedOn: (ack: number): boolean => {
      const isAnswer = last !== null && ack < last.sequence && performance.now() - last.at <= ASK_AGAIN_MS
      last = null
      return isAnswer
    },
  }
}
