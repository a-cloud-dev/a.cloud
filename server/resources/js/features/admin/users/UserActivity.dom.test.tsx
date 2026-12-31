import { expect, test, vi } from 'vitest'
import type { AuditEventView } from '@/types/api'

const SIGNED_IN: AuditEventView = { id: 1, at: 0, actor: 'anna', action: 'auth.login', outcome: 'ok', objectType: 'user', objectId: '7', objectLabel: 'anna', ip: '192.0.2.1', userAgent: '', details: {} }

test('the activity of a person never shows the name of a text while the texts are on their way', async () => {
  vi.resetModules()
  let arrive: () => void = () => undefined
  const underway = new Promise<void>((done) => (arrive = done))
  vi.doMock('@/i18n/en/trail', async (original) => {
    await underway
    return original()
  })
  const { loadTexts, setLocale } = await import('@/i18n')
  const { act } = await import('react')
  const { draw, startPage } = await import('@/test-page')
  startPage()
  setLocale('en')
  await loadTexts(['administration'], 'en')
  const { UserActivity } = await import('./UserActivity')
  await draw(<UserActivity username="anna" events={[SIGNED_IN]} />)
  expect(document.body.textContent).toContain('Recent activity')
  expect(document.body.textContent).not.toMatch(/audit\.\w/)
  arrive()
  await vi.waitFor(async () => {
    await act(async () => undefined)
    expect(document.body.textContent).toContain('anna signed in')
  }, { timeout: 30_000 })
  expect(document.body.textContent).not.toMatch(/audit\.\w/)
})
