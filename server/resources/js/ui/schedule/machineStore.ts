import { IDLE, reduce, type Action, type Config, type Emit, type MachineState } from './machine'

export type MachineStore = {
  get: () => MachineState
  subscribe: (listener: () => void) => () => void
  dispatch: (action: Action, config: Config) => Emit | null
}

export function createMachineStore(): MachineStore {
  let state: MachineState = IDLE
  const listeners = new Set<() => void>()
  return {
    get: () => state,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    dispatch: (action, config) => {
      const step = reduce(state, action, config)
      if (step.state !== state) {
        state = step.state
        listeners.forEach((listener) => listener())
      }
      return step.emit
    },
  }
}
