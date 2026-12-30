import { router } from '@inertiajs/react'
import { CONFIRMATION_REQUIRED, askConfirmation } from './confirmation'
import { visitAgain } from './visitAgain'

export function confirmRefusedVisits(): () => void {
  const refused = new Set<string>()
  const offError = router.on('error', ({ detail: { errors, visitId } }) => {
    if (errors.confirmation === CONFIRMATION_REQUIRED && visitId !== undefined) refused.add(visitId)
  })
  const offFinish = router.on('finish', ({ detail: { visit } }) => {
    if (refused.delete(visit.id)) askConfirmation(() => visitAgain(visit))
  })
  return () => {
    offError()
    offFinish()
  }
}
