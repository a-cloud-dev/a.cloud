import { DEVICE_PATIENCE_MS } from '../../limits.ts'
import { deviceAccess } from './access.ts'
import { askedChange, askedName, askedNames, askedPrefix, askedSentence } from './asked.ts'
import { readNames, readValues, writeChange } from './contents.ts'
import { deviceLocks } from './locks.ts'
import { keepSentence } from './sentences.ts'

export type StoreOp = 'get' | 'keys' | 'change' | 'clear' | 'lock' | 'unlock' | 'beforeSignOut'

export function openDeviceStore(person: number, app: string) {
  const locks = deviceLocks({ person, app })
  const { within, anew } = deviceAccess({ person, app })

  const change = async (data: unknown): Promise<null> => {
    const asked = askedChange(data)
    await within((place) => locks.alone(() => writeChange(place, asked), DEVICE_PATIENCE_MS))
    return null
  }

  const act = async (op: StoreOp, data: unknown): Promise<unknown> => {
    if (op === 'change') return change(data)
    if (op === 'clear') return anew()
    if (op === 'lock') return locks.hold(askedName(data))
    if (op === 'unlock') return locks.release(data)
    if (op === 'beforeSignOut') {
      const sentence = askedSentence(data)
      return within((place) => keepSentence(place, sentence))
    }
    if (op === 'keys') {
      const prefix = askedPrefix(data)
      return within((place) => readNames(place, prefix))
    }
    const names = askedNames(data)
    return within((place) => readValues(place, names))
  }

  return { act, close: locks.close }
}

export type DeviceStore = ReturnType<typeof openDeviceStore>
