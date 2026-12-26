import { router } from '@inertiajs/react'
import { call } from '@/http/client'

export function markRead(body: { id: string }): () => void {
  const marked = call<null>('post', '/notifications/read', body).catch(() => undefined)
  return () => void marked.then(() => router.reload({ only: ['notifications'] }))
}
