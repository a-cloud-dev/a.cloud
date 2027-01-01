import { expect, it } from 'vitest'
import { translatorFor } from '@/i18n'
import type { AuditEventView } from '@/types/api'
import { sentenceOf } from './model'

const ENTRY: AuditEventView = {
  id: 1,
  at: 0,
  actor: '',
  action: 'component.work_failed',
  outcome: 'failure',
  objectType: 'app',
  objectId: 'notes',
  objectLabel: 'Notes',
  ip: '',
  userAgent: '',
  details: {},
}

it('names the server where no person did something', () => {
  expect(sentenceOf(translatorFor('en'), ENTRY)).toMatch(/^The server /)
  expect(sentenceOf(translatorFor('de'), ENTRY)).toMatch(/^Der Server /)
})

it('names a visitor where somebody did something without signing in', () => {
  const entry = { ...ENTRY, actor: 'a visitor', action: 'component.deny', ip: '192.0.2.7' }
  expect(sentenceOf(translatorFor('en'), entry)).toMatch(/^A visitor /)
  expect(sentenceOf(translatorFor('de'), entry)).toMatch(/^Ein Besucher /)
})

it('says that somebody replaced a secret of their own', () => {
  const entry = { ...ENTRY, actor: 'ada', action: 'component.secret_of_person.replace' }
  expect(sentenceOf(translatorFor('en'), entry)).toBe('ada replaced a secret of their own in the app “Notes”')
  expect(sentenceOf(translatorFor('de'), entry)).toBe('ada hat in der App „Notes“ ein eigenes Geheimnis ersetzt')
})
