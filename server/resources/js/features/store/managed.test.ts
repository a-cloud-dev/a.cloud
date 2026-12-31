import { beforeAll, expect, test } from 'vitest'
import { loadTexts, translatorFor } from '@/i18n'
import { formatterFor } from '@/i18n/format'
import { managedSentence } from './managed'

beforeAll(async () => {
  await loadTexts(['store'], 'de')
  await loadTexts(['store'], 'en')
})

const said = (locale: 'de' | 'en', errors: Record<string, string>) => managedSentence(translatorFor(locale), formatterFor(locale), errors)

test('a refusal of a managed app is said in the language of the person', () => {
  const managed = { management: 'managed', app: 'Mail', manager: 'terraform-prod' }
  expect(said('de', managed)).toBe('Mail wird von terraform-prod verwaltet. Ändere es in der Datei.')
  expect(said('en', managed)).toBe('Mail is managed by terraform-prod. Change it in the file.')
})

test('a stopped app says who stopped it, when and why', () => {
  const stopped = { management: 'stopped', app: 'Mail', by: 'Anna', at: '1798700000', why: 'sends to wrong people' }
  expect(said('en', stopped)).toMatch(/^Mail was switched off by Anna on Dec 3[01], 2026: “sends to wrong people”\./)
  expect(said('de', { ...stopped, by: '' })).toContain('von der Verwaltung')
})

test('other refusals are not of the management', () => {
  expect(said('en', { generation: 'cycle' })).toBeNull()
  expect(said('en', { management: 'toString' })).toBeNull()
})
