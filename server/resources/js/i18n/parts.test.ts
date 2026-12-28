import { expect, test, vi } from 'vitest'

test('the texts of the administration are there once an administration page asks for them', async () => {
  vi.resetModules()
  const i18n = await import('./index')
  await i18n.loadLocale('de')
  expect(i18n.hasMessage('common.cancel', 'de')).toBe(true)
  expect(i18n.hasMessage('admin.sso.lead', 'de')).toBe(false)
  await i18n.loadTexts(['administration'], 'de')
  expect(i18n.hasMessage('admin.sso.lead', 'de')).toBe(true)
  await i18n.loadLocale('en')
  expect(i18n.hasMessage('admin.sso.lead', 'en')).toBe(true)
})

test('texts that did not arrive are asked for again', async () => {
  vi.resetModules()
  vi.doMock('./de/administration', () => {
    throw new Error('the connection broke')
  })
  const i18n = await import('./index')
  await expect(i18n.loadTexts(['administration'], 'de')).rejects.toThrow()
  vi.doUnmock('./de/administration')
  await i18n.loadTexts(['administration'], 'de')
  expect(i18n.hasMessage('admin.sso.lead', 'de')).toBe(true)
})
