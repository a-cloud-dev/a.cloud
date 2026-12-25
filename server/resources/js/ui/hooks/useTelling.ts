import { useEffect } from 'react'
import { router } from '@inertiajs/react'

export function useTelling(header: string, value: string) {
  useEffect(
    () =>
      router.on('before', (event) => {
        event.detail.visit.headers[header] = value
      }),
    [header, value],
  )
}
