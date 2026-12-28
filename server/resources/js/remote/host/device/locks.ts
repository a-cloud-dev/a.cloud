import { DEVICE_LOCKS } from '../../limits.ts'
import { StoreRefused } from './refused.ts'

export function deviceLocks({ person, app }: { person: number; app: string }) {
  const closing = new AbortController()
  const held = new Map<string, () => void>()
  let wanted = 0
  const nameOf = (kind: 'own' | 'write', name = '') => `acloud-device ${JSON.stringify([person, app, kind, name])}`

  const alone = async (work: () => Promise<void>, patience: number): Promise<void> => {
    const signal = AbortSignal.timeout(patience)
    try {
      await navigator.locks.request(nameOf('write'), { signal }, work)
    } catch (cause) {
      throw signal.aborted && !(cause instanceof StoreRefused) ? new StoreRefused('unavailable', 'another tab does not let go') : cause
    }
  }

  const hold = (name: string): Promise<string> => {
    if (!navigator.locks) throw new StoreRefused('unavailable', 'this browser keeps nothing here')
    if (wanted >= DEVICE_LOCKS) throw new StoreRefused('full', 'too many locks at once')
    wanted += 1
    return new Promise<string>((granted, refused) => {
      const until = () =>
        new Promise<void>((release) => {
          const token = crypto.randomUUID()
          held.set(token, release)
          granted(token)
        })
      navigator.locks
        .request(nameOf('own', name), { signal: closing.signal }, until)
        .catch(() => refused(new StoreRefused('unavailable', 'the surface was closed')))
        .finally(() => (wanted -= 1))
    })
  }

  const release = (token: unknown): null => {
    if (typeof token !== 'string') throw new StoreRefused('invalid', 'no such lock')
    held.get(token)?.()
    held.delete(token)
    return null
  }

  const close = () => {
    closing.abort()
    held.forEach((letGo) => letGo())
    held.clear()
  }

  return { alone, hold, release, close }
}
