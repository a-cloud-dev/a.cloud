import type { ComponentType } from 'react'
import { readyView } from '@/ui/readyView'

type LateFile<Parts> = {
  part: <P extends object>(pick: (parts: Parts) => ComponentType<P>) => ComponentType<P>
  prepare: () => Promise<void>
  isReady: () => boolean
}

export function lateFile<Parts>(load: () => Promise<Parts>): LateFile<Parts> {
  const prepares: (() => Promise<void>)[] = []
  let ready = false
  let fetching: Promise<Parts> | null = null

  const parts = () =>
    (fetching ??= load().catch((reason: unknown) => {
      fetching = null
      throw reason
    }))

  return {
    part: (pick) => {
      const { View, prepare } = readyView(() => parts().then(pick))
      prepares.push(prepare)
      return View
    },
    prepare: async () => {
      await Promise.all(prepares.map((prepare) => prepare()))
      ready = true
    },
    isReady: () => ready,
  }
}
