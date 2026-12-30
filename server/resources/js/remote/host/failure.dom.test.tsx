import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { describe, expect, test, vi } from 'vitest'
import { RemoteView } from './RemoteView.tsx'
import { sessionFor } from './sessionFor.ts'

let admin = false

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), usePage: () => ({ props: { me: { isAdmin: admin } } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

async function stopped(isAdmin: boolean) {
  admin = isAdmin
  const plugin = { id: `p${Number(isAdmin)}`, name: 'Notes', icon: 'note' as const, nav: [], bundle: '/x.js', digest: 'x' }
  sessionFor(plugin, (_plugin, { fail }) => {
    queueMicrotask(() => fail('Callout cannot hold that content'))
    return { post: () => undefined, destroy: () => undefined }
  })
  const container = document.createElement('div')
  const root = createRoot(container)
  await act(async () => root.render(<RemoteView plugin={plugin} shown={{ view: 'Notes', data: {}, errors: {}, locale: 'en' }} />))
  await act(async () => undefined)
  const text = container.textContent
  act(() => root.unmount())
  return text
}

describe('a page that was stopped', () => {
  test('tells an administrator why', async () => {
    expect(await stopped(true)).toContain('Callout cannot hold that content')
  })

  test('tells others no technical reason', async () => {
    expect(await stopped(false)).not.toContain('Callout')
  })
})
