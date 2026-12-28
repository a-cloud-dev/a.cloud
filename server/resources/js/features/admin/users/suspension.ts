import { router } from '@inertiajs/react'
import type { Translator } from '@/i18n'
import { serverError } from '@/i18n/serverErrors'
import { notifyError } from '@/ui/dom/snackbar'
import type { AdminUser } from '@/types/api'

export function toggleSuspension(user: AdminUser, t: Translator): void {
  router.put(
    `/admin/users/${user.id}`,
    { displayName: user.displayName, email: user.email, isAdmin: user.isAdmin, isDisabled: !user.isDisabled, quotaBytes: user.usage.quota },
    { preserveScroll: true, preserveState: true, onError: (errors) => notifyError(Object.values(errors).map((code) => serverError(t, code)).join(' ')) },
  )
}
