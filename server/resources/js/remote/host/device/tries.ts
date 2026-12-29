import { later } from '@/ui/timers'
import { DEVICE_TRY_AGAIN_MS } from '../../limits.ts'
import type { Owner } from './opening.ts'
import type { StoreRefused } from './refused.ts'

type Tries = { refused?: { at: number; why: StoreRefused }; begunAt?: number }

const all = new Map<string, Tries>()

const isRecent = (at: number): boolean => performance.now() - at < DEVICE_TRY_AGAIN_MS

export function triesOf({ person, app }: Owner) {
  const name = JSON.stringify([person, app])
  const now = (): Tries => all.get(name) ?? {}

  const refusedLately = (): StoreRefused | undefined => {
    const { refused } = now()
    return refused && isRecent(refused.at) ? refused.why : undefined
  }

  const refused = (why: StoreRefused): void => void all.set(name, { ...now(), refused: { at: performance.now(), why } })

  const begin = async (): Promise<void> => {
    const { begunAt } = now()
    const wait = begunAt !== undefined && isRecent(begunAt) ? begunAt + DEVICE_TRY_AGAIN_MS - performance.now() : 0
    all.set(name, { begunAt: performance.now() + wait })
    if (wait > 0) await new Promise((resolve) => later(() => resolve(undefined), wait))
  }

  return { refusedLately, refused, begin }
}
