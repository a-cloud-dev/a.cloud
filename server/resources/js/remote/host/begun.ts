import type { Errors } from '@a-cloud/ui/protocol'
import type { TreeNode } from '@a-cloud/ui/check'
import { tNow } from '@/i18n'
import { notifyError } from '@/ui/dom/snackbar'
import { arrival, take, type Carried } from './carried.ts'
import { createHanding, type Sent } from './handing.ts'
import { createTouch, isSaving } from './touch.ts'

const REFUSED: Errors = { visit: 'begun' }

export function createBegun(app: string, { changed, hasWindows }: { changed: () => void; hasWindows: () => boolean }) {
  const touch = createTouch(changed)
  const handing = createHanding(app)
  let current: Carried | null = null
  let isNew = false
  let isComing = false
  let isShown = false
  let hadWindows = false
  let turn = 0

  const begin = (next: Carried | null) => {
    if (next === null) {
      if (touch.isTouched()) isShown = false
      return
    }
    hadWindows = hasWindows()
    current = next
    isNew = true
    isShown = true
    handing.add(next)
    touch.begin()
  }

  return {
    mounted: (again: () => void) => {
      turn += 1
      const mine = turn
      const coming = arrival()
      isComing = coming !== null
      if (!coming) return begin(take(app))
      void coming.then(() => {
        if (mine !== turn) return
        isComing = false
        const arrived = take(app)
        begin(arrived)
        if (!arrived) notifyError(tNow('begin.lost'))
        changed()
        again()
      })
    },
    isComing: () => isComing,
    once: () => {
      if (!current?.message || !isNew) return {}
      isNew = false
      return { begun: current.message }
    },
    drawn: touch.drawn,
    look: touch.look,
    free: touch.free,
    acted: (name: string, node: TreeNode | undefined) => {
      if (handing.isEmpty()) return
      if (touch.did(name) && isSaving(name, node)) handing.pressed()
    },
    sending: async <T extends Sent>(message: T, send: (message: T, isHeld: boolean) => Promise<Errors>): Promise<Errors> => {
      touch.look()
      const isHeld = !touch.isTouched()
      if (message.method === 'get') return send(message, isHeld)
      if (isHeld) return REFUSED
      if (handing.isEmpty()) return send(message, false)
      const errors = await handing.sending(message, (given) => send(given, false))
      if (message.t === 'visit' && !message.background && Object.keys(errors).length === 0) {
        isShown = false
        changed()
      }
      return errors
    },
    left: (): boolean => {
      isShown = false
      if (touch.isTouched() || hadWindows) return false
      touch.end()
      handing.end()
      current = null
      return true
    },
    holdsBack: () => !touch.isTouched(),
    isPassing: () => !handing.isEmpty(),
    shown: () => (isShown ? current : null),
    now: () => current,
    file: handing.file,
    whatOf: handing.whatOf,
    rows: handing.rows,
  }
}
