import { router } from '@inertiajs/react'
import { openChatStream } from '@/http/chat'
import { refresher } from './model/refresher'

export const chatRefresh = refresher((request) => router.reload({ only: ['chat'], ...request }))

export function openChatUpdates(onChange: () => void, onOpen: (open: boolean) => void): () => void {
  const stops = [
    router.on('start', ({ detail: { visit } }) => {
      if (!visit.async && !visit.prefetch) chatRefresh.hold(visit.id)
    }),
    router.on('finish', ({ detail: { visit } }) => chatRefresh.release(visit.id)),
    openChatStream(onChange, onOpen),
  ]
  return () => {
    for (const stop of stops) stop()
    chatRefresh.reset()
  }
}
