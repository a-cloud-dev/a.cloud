import { expect, test } from 'vitest'
import type { GuestMessage, HostMessage } from '@a-cloud/ui/protocol'
import { createSession } from './session.ts'

const plugin = { id: 'notes', name: 'Notes', icon: 'note' as const, nav: [], bundle: '/apps/notes/bundle/x.js', digest: 'x' }

test('a page is told whether the window is as narrow as a phone, and when that changes', async () => {
  const posted: HostMessage[] = []
  let speak: (message: GuestMessage) => void = () => undefined
  const session = createSession(plugin, async () => (events) => {
    speak = events.message
    return { post: (message) => void posted.push(message), destroy: () => undefined }
  })

  session.narrowed(true)
  session.mount({ view: 'Main', data: {}, errors: {}, locale: 'en' })
  await new Promise((resolve) => setTimeout(resolve, 0))
  speak({ t: 'ready' })
  session.narrowed(false)
  session.narrowed(false)

  expect(posted.map((message) => (message.t === 'mount' || message.t === 'narrow' ? [message.t, message.narrow] : message.t))).toEqual([
    ['mount', true],
    ['narrow', false],
  ])
  session.destroy()
})
