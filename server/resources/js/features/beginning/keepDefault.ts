import { router } from '@inertiajs/react'

export const keepDefault = (what: string, app: string | null, done: () => void = () => undefined): void =>
  router.put('/account/begins', { what, app }, { preserveScroll: true, preserveState: true, onFinish: done })
