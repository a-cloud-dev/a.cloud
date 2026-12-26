import { expect, test } from 'vitest'
import { translatorFor } from '@/i18n'
import { ruleErrors } from './fieldErrors'
import { actionLabel } from './ruleText'

const t = translatorFor('en')

test('an error of the server is told in words under its own control', () => {
  const faults = ruleErrors(t, (field) => (field === 'scope' ? 'the scope does not exist' : null))
  expect(faults.scope).toContain('no longer exists')
  expect(faults.name).toBeNull()
})

test('actions have a short readable name', () => {
  expect(actionLabel(t, 'files.share.link')).toBe('Create public links')
  expect(actionLabel(t, 'unknown.action')).toBe('unknown.action')
})
