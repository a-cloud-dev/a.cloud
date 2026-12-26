import { router } from '@inertiajs/react'
import { CONFIRMATION_REQUIRED, askConfirmation } from '@/http/confirmation'

export function postConfirmed(url: string): void {
  router.post(
    url,
    {},
    {
      preserveScroll: true,
      onError: (errors) => {
        if (errors.confirmation === CONFIRMATION_REQUIRED) askConfirmation(() => postConfirmed(url))
      },
    },
  )
}
