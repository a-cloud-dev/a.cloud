import { DEVICE_ASK_AGAIN_MS } from '../../limits.ts'
import { admitted, begin, type Owner } from './opening.ts'
import { StoreRefused } from './refused.ts'
import type { Place } from './sealing.ts'
import { settle } from './settling.ts'
import { triesOf } from './tries.ts'

const refusedBy = (cause: unknown): StoreRefused => (cause instanceof StoreRefused ? cause : new StoreRefused('unavailable', cause instanceof Error ? cause.message : undefined))

export function deviceAccess(owner: Owner) {
  const tries = triesOf(owner)
  let epoch: string | undefined
  let opened: Promise<string> | undefined
  let ended: StoreRefused | undefined
  let askedAt = 0

  const refuse = (cause: unknown): never => {
    const refused = refusedBy(cause)
    if (refused.code === 'ended') ended = refused
    throw refused
  }

  const start = async (anew: boolean): Promise<string> => {
    if (anew) await tries.begin()
    const lately = anew ? undefined : tries.refusedLately()
    if (lately) throw lately
    askedAt = performance.now()
    return begin(owner, epoch, anew).catch((cause: unknown) => {
      const refused = refusedBy(cause)
      tries.refused(refused)
      throw refused
    })
  }

  const open = async (anew: boolean): Promise<Place> => {
    if (ended) throw ended
    if (anew || !opened) {
      const opening = start(anew)
      opened = opening
      opening.catch(() => {
        if (opened === opening) opened = undefined
      })
    }
    epoch = await opened
    if (epoch === undefined) throw new StoreRefused('unavailable')
    return { ...owner, epoch }
  }

  const askAgain = () => {
    if (!opened || performance.now() - askedAt < DEVICE_ASK_AGAIN_MS) return
    askedAt = performance.now()
    settle([owner.app])
      .then((view) => admitted(view, owner))
      .catch((cause: unknown) => {
        if (cause instanceof StoreRefused) opened = undefined
      })
  }

  const within = async <Answer>(work: (place: Place) => Promise<Answer>): Promise<Answer> => {
    askAgain()
    return open(false).then(work).catch(refuse)
  }

  const anew = async (): Promise<null> => {
    await open(true).catch(refuse)
    return null
  }

  return { within, anew }
}
