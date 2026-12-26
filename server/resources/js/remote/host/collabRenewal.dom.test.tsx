import { act } from 'react'
import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { liveRooms } from '@/http/liveRooms'
import './collab.tsx'
import { cleanup, draw } from './testing.dom.tsx'

const { reload } = vi.hoisted(() => ({ reload: vi.fn() }))

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null, usePage: () => ({ props: {} }), router: { reload } }))

afterEach(cleanup)

const text = (id: number, room: string): WireNode => [id, 'RichText', { label: 'Text', value: null, session: { kind: 'draft', id: room } }, ['change', 'save'], []]
const closed = (id: string, reason: string) => act(async () => void liveRooms.receive({ t: 'closed', room: { kind: 'draft', id }, reason }))

test('a page whose shared texts are closed by an update loads itself again, once', async () => {
  await draw([text(2, '1'), text(3, '2'), text(4, '3')], {}, {}, [2, 3, 4])
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(liveRooms.wanted()).toBe(true)
  })

  await closed('1', 'revoked')
  expect(reload).not.toHaveBeenCalled()
  await closed('2', 'updated')
  await closed('3', 'updated')

  expect(reload).toHaveBeenCalledOnce()
})
