import { act } from 'react'
import { http } from '@inertiajs/react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import type { ShareView } from '@/types/api'
import { useShareList, type ShareList } from './useShareList'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const share = (id: number, role: ShareView['role']): ShareView => ({ id, nodeId: 4, grantee: { kind: 'link', url: '/s/tides', hasPassword: false }, role, expiresAt: null })

let root: Root
let list: ShareList

async function opened(answer: () => Promise<{ status: number; data: string; headers: Record<string, string> }>) {
  const request = vi.spyOn(http.getClient(), 'request').mockImplementation(answer)
  function Shown() {
    list = useShareList(4)
    return null
  }
  root = createRoot(document.createElement('div'))
  await act(async () => root.render(<Shown />))
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)))
  return request
}

const roles = () => list.shares.map(({ id, role }) => [id, role])

afterEach(async () => {
  await act(async () => root.unmount())
  vi.restoreAllMocks()
})

test('what is shared, changed and taken back here stays without asking again', async () => {
  const request = await opened(async () => ({ status: 200, data: JSON.stringify([share(1, 'viewer'), share(2, 'viewer')]), headers: {} }))
  expect(roles()).toEqual([[1, 'viewer'], [2, 'viewer']])

  await act(async () => list.add(share(3, 'viewer')))
  await act(async () => list.replace(share(1, 'editor')))
  await act(async () => list.remove(2))

  expect(roles()).toEqual([[1, 'editor'], [3, 'viewer']])
  expect(request).toHaveBeenCalledOnce()
})

test('a list that cannot be read is an empty one, not one that loads forever', async () => {
  await opened(() => Promise.reject(new Error('offline')))
  expect([list.loaded, list.shares]).toEqual([true, []])
})
