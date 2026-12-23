import { expect, test, vi } from 'vitest'

test('a translator is renewed once its language has loaded, so that memoised texts change with it', async () => {
  vi.resetModules()
  const { loadLocale, translatorFor } = await import('./index')
  await loadLocale('en')
  const early = translatorFor('de')
  expect(early('common.cancel')).toBe('Cancel')
  await loadLocale('de')
  expect(translatorFor('de')).not.toBe(early)
  expect(translatorFor('de')('common.cancel')).toBe('Abbrechen')
  expect(translatorFor('de')).toBe(translatorFor('de'))
})
