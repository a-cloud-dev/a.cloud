import { createStore, type Store } from '../store'
import { IDLE, reduce, type Action, type Config, type Emit, type MachineState } from './machine'

export type MachineStore = Pick<Store<MachineState>, 'get' | 'subscribe'> & { dispatch: (action: Action, config: Config) => Emit | null }

export function createMachineStore(): MachineStore {
  const { get, set, subscribe } = createStore<MachineState>(IDLE)
  return {
    get,
    subscribe,
    dispatch: (action, config) => {
      const step = reduce(get(), action, config)
      set(step.state)
      return step.emit
    },
  }
}
