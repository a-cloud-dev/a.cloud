import type { DeviceStore, StoreOp } from './device/store.ts'
import { StoreRefused } from './device/refused.ts'

export function surfaceStore(person: number | undefined, app: string) {
  let store: Promise<DeviceStore> | undefined
  let closed = false

  const open = async (): Promise<DeviceStore> => {
    if (person === undefined) throw new StoreRefused('ended')
    const { openDeviceStore } = await import('./device/store.ts').catch(() => {
      store = undefined
      throw new StoreRefused('unavailable')
    })
    const opened = openDeviceStore(person, app)
    if (closed) opened.close()
    return opened
  }

  return {
    act: async (op: StoreOp, data: unknown): Promise<unknown> => (await (store ??= open())).act(op, data),
    close: () => {
      closed = true
      void store?.then((opened) => opened.close(), () => undefined)
    },
  }
}
