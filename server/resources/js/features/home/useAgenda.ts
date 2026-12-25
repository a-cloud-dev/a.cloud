import { useState } from 'react'
import { router } from '@inertiajs/react'
import { useWhenVisible } from '@/ui/hooks/useWhenVisible'

export function useAgenda(now: number): void {
  const day = new Date(now).toDateString()
  const [asked, setAsked] = useState('')
  useWhenVisible(asked !== day, String(now), () => {
    setAsked(day)
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone
    router.reload({ only: ['agenda'], data: { tz }, preserveUrl: true })
  })
}
