import { router } from '@inertiajs/react'
import type { Translator } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { notifyError } from '@/ui/dom/snackbar'
import type { AdminUser } from '@/types/api'

export function tellErrors(t: Translator): (errors: Record<string, string>) => void {
  return (errors) => notifyError(Object.values(errors).map((code) => serverError(t, code)).join(' '))
}

export function toggleSuspension(user: AdminUser, t: Translator): void {
  router.put(
    `/admin/users/${user.id}/suspension`,
    { isSuspended: !user.isDisabled },
    { preserveScroll: true, preserveState: true, onError: tellErrors(t) },
  )
}
