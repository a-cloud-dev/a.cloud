import { expect, test } from 'vitest'
import { translatorFor } from '@/i18n'
import { errorAt, errorsElsewhere } from './fieldErrors'
import { actionLabel } from './ruleText'

const t = translatorFor('en')

test('a server field error lands under its own control and an unknown field stays general', () => {
  const errors = { scope: 'the scope does not exist', effect: 'invalid' }
  expect(errorAt(t, errors, 'scope')).toContain('no longer exists')
  expect(errorAt(t, errors, 'name')).toBeNull()
  expect(errorsElsewhere(t, errors)).toEqual([t('error.code.invalid', { n: 0 })])
  expect(errorsElsewhere(t, {})).toEqual([])
})

test('actions have a short readable name', () => {
  expect(actionLabel(t, 'files.share.link')).toBe('Create public links')
  expect(actionLabel(t, 'unknown.action')).toBe('unknown.action')
})
