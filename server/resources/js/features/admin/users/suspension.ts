import { router } from '@inertiajs/react'
import type { AdminUser } from '@/types/api'

export function toggleSuspension(user: AdminUser): void {
  router.put(
    `/admin/users/${user.id}`,
    { displayName: user.displayName, email: user.email, isAdmin: user.isAdmin, isDisabled: !user.isDisabled, quotaBytes: user.usage.quota },
    { preserveScroll: true, preserveState: true },
  )
}
