import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test, vi } from 'vitest'
import type { AiChatResponse } from '@/types/api'
import { AiPanel } from './AiPanel'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), usePage: () => ({ url: '/files', props: {} }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const TIRED: AiChatResponse = {
  reply: '',
  notice: 'steps_used_up',
  toolCalls: [{ id: '1', tool: 'search_suite', app: 'files', told: { kind: 'hits', count: 2, query: 'heron' }, ok: true }],
  pendingActions: [],
  images: [],
  blocks: [],
}

test('the panel tells in words what the assistant did, and sends them along with the next question', async () => {
  const sent: string[] = []
  vi.stubGlobal('fetch', async (_url: string, init: RequestInit) => {
    sent.push(String(init.body))
    return new Response(`data: ${JSON.stringify({ event: 'done', response: TIRED })}\n\n`)
  })
  const host = document.body.appendChild(document.createElement('div'))
  const root = createRoot(host)
  const ask = () => act(async () => host.querySelector('button')?.click())
  await act(async () => root.render(<AiPanel />))
  await ask()

  expect(host.textContent).toContain('2 hits for “heron”')
  expect(host.textContent).toContain('The largest number of steps is reached.')

  const field = host.querySelector('textarea')
  await act(async () => {
    if (!field) return
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(field, 'Go on')
    field.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await act(async () => void field?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))
  expect(sent.at(-1)).toContain('The largest number of steps is reached.')
  expect(sent).toHaveLength(2)
  await act(() => root.unmount())
})
