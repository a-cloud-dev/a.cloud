import { beforeEach, expect, test } from 'vitest'
import type { AiSettingsView as Settings } from '@/types/api'
import { answerErrors, answerFlash, answerWith, choose, control, draw, field, press, startPage, type } from '@/test-page'
import { AiSettingsView } from './AiSettingsView'

const STORED: Settings = { enabled: true, provider: 'ollama', endpoint: 'http://127.0.0.1:11434', model: 'small', hasApiKey: true, confirmation: 'write_only', disabledApps: [], allowExternalMcp: false, maxSteps: 5 }
const SENT = { enabled: true, provider: 'ollama', endpoint: STORED.endpoint, model: 'small', apiKey: null, clearApiKey: false, confirmation: 'write_only', disabledApps: [], allowExternalMcp: false }

const saved = () => answerErrors({})

beforeEach(startPage)

test('an empty key field keeps the stored key', async () => {
  const seen = answerWith(saved)
  await draw(<AiSettingsView settings={STORED} />)
  await press('Save settings')

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/ai'), data: SENT })
})

test('a new key is sent once and then leaves the field', async () => {
  const seen = answerWith(saved)
  await draw(<AiSettingsView settings={STORED} />)
  await type('API key / token', ' example ')
  await press('Save settings')

  expect(seen[0]?.data).toEqual({ ...SENT, apiKey: 'example' })
  expect(field('API key / token').value).toBe('')
})

test('removing the stored key is offered once and sent', async () => {
  const seen = answerWith(saved)
  await draw(<AiSettingsView settings={STORED} />)
  await press('Remove saved key')
  expect(() => control('Remove saved key')).toThrow()
  await press('Save settings')

  expect(seen[0]?.data).toEqual({ ...SENT, clearApiKey: true })
})

test('another provider brings its own address', async () => {
  answerWith(saved)
  await draw(<AiSettingsView settings={STORED} />)
  await choose('Model provider', 'Anthropic Claude')

  expect(field('Endpoint URL').value).toBe('https://api.anthropic.com')
})

test('a model found by the test can be taken over', async () => {
  const seen = answerWith(() => answerFlash({ aiTest: { fault: null, models: ['small', 'large'] } }))
  await draw(<AiSettingsView settings={STORED} />)
  await press('Test connection')
  await press('large')

  expect(seen[0]).toMatchObject({ method: 'post', url: expect.stringContaining('/admin/ai/test') })
  expect(field('Model name').value).toBe('large')
})

test('a test in vain says why in the language of the page', async () => {
  answerWith(() => answerFlash({ aiTest: { fault: 'key_refused', models: [] } }))
  const page = await draw(<AiSettingsView settings={STORED} />)
  await press('Test connection')

  expect(page.textContent).toContain('The AI provider refuses the key.')
})

test('a refused save keeps what was typed and says why at the field', async () => {
  answerWith(() => answerErrors({ model: 'invalid model name' }))
  const page = await draw(<AiSettingsView settings={STORED} />)
  await type('Model name', 'other')
  await press('Save settings')

  expect(field('Model name').value).toBe('other')
  expect(page.textContent).toContain('invalid model name')
})
