import { act } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import { answerErrors, answerWith, draw, field, press, startPage, type } from '@/test-page'
import { NewKeyDialog } from './NewKeyDialog'

vi.mock('@inertiajs/react', async (original) => ({
  ...(await original<typeof import('@inertiajs/react')>()),
  usePage: () => ({ props: { me: { showsPosition: true } }, url: '/admin/managers' }),
}))

beforeEach(startPage)

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))

async function toggle(name: string) {
  await act(async () => document.querySelector<HTMLInputElement>(`input[name="${name}"]`)?.click())
}

test('a key gets exactly the ticked rights, and its secret is shown afterwards', async () => {
  const seen = answerWith((request) => (request.method === 'get' ? answerErrors({}) : { status: 201, data: JSON.stringify({ id: 1, secret: 'acmanage_once' }) }))
  await draw(<NewKeyDialog apps={[{ id: 'mail', name: 'Mail' }]} onClose={() => undefined} />)
  await type('Name of the program', 'terraform-prod')
  await toggle('apps:write')
  await toggle('apps:approve')
  expect(document.body.textContent).toContain('without asking you')
  await toggle('apps:approve')
  expect(document.body.textContent).not.toContain('without asking you')
  await toggle('takesOver')
  await press('Create key')
  await settle()

  const sent = seen.find((request) => request.method === 'post')
  expect(sent?.data).toEqual({ manager: 'terraform-prod', name: 'terraform-prod', abilities: ['apps:read'], networks: [], apps: [], takesOver: true, days: 90 })
  expect(field('Key').value).toBe('acmanage_once')
})
