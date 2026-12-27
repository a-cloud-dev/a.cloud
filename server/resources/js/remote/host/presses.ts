const PRESSES: ReadonlySet<string> = new Set(['press', 'choose', 'action', 'second', 'command', 'submit', 'file', 'back', 'title'])

export const isPress = (name: string): boolean => PRESSES.has(name) && navigator.userActivation?.isActive === true

export function createPresses() {
  let last: number | null = null
  let isByFrame = false
  return {
    acted: (name: string, sequence: number) => {
      if (!isByFrame && isPress(name)) last = sequence
    },
    byFrame: (run: () => void) => {
      isByFrame = true
      try {
        run()
      } finally {
        isByFrame = false
      }
    },
    passedOn: (ack: number): boolean => {
      const isAnswer = last !== null && ack < last
      last = null
      return isAnswer
    },
  }
}
