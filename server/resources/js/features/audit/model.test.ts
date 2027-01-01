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
