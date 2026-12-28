import { router } from '@inertiajs/react'
import type { FirstTimeZoneRequest } from '@/types/api'
import { call, HttpFailure } from './client'
import { readRemembered, writeRemembered } from './pluginState'

const REFUSED = 'acloud.timeZone.refused'

let isTelling = false

export async function tellFirstTimeZone(person: string): Promise<void> {
  if (isTelling || person in readRemembered(REFUSED)) return
  isTelling = true
  const body: FirstTimeZoneRequest = { timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone }
  try {
    await call<null>('put', '/account/time-zone', body)
    router.reload({ only: ['me', 'profile'] })
  } catch (cause) {
    if (cause instanceof HttpFailure && cause.status !== 0) writeRemembered(REFUSED, { [person]: true })
  } finally {
    isTelling = false
  }
}
