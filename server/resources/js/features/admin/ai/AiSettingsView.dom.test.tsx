import { expect, test } from 'vitest'
import type { AiSettingsView as Settings } from '@/types/api'
import { answerWith, choose, control, draw, field, press, type } from '@/test-page'
import { AiSettingsView } from './AiSettingsView'

const STORED: Settings = { enabled: true, provider: 'ollama', endpoint: 'http://127.0.0.1:11434', model: 'small', hasApiKey: true, confirmation: 'write_only', disabledApps: [], allowExternalMcp: false, maxSteps: 5 }
const SENT = { enabled: true, provider: 'ollama', endpoint: STORED.endpoint, model: 'small', apiKey: null, clearApiKey: false, confirmation: 'write_only', disabledApps: [], allowExternalMcp: false }

const answer = (body: object) => () => ({ status: 200, data: JSON.stringify(body) })

test('an empty key field keeps the stored key', async () => {
  const seen = answerWith(answer(STORED))
  await draw(<AiSettingsView settings={STORED} />)
  await press('Save settings')

  expect(seen[0]).toMatchObject({ method: 'put', url: '/admin/ai', data: SENT })
})

test('a new key is sent once and then leaves the field', async () => {
  const seen = answerWith(answer(STORED))
  await draw(<AiSettingsView settings={STORED} />)
  await type('API key / token', ' example ')
  await press('Save settings')

  expect(seen[0]?.data).toEqual({ ...SENT, apiKey: 'example' })
  expect(field('API key / token').value).toBe('')
})

test('removing the stored key is sent and the page then offers no removal', async () => {
  const seen = answerWith(answer({ ...STORED, hasApiKey: false }))
  await draw(<AiSettingsView settings={STORED} />)
  await press('Remove saved key')
  await press('Save settings')

  expect(seen[0]?.data).toEqual({ ...SENT, clearApiKey: true })
  expect(() => control('Remove saved key')).toThrow()
})

test('another provider brings its own address', async () => {
  answerWith(answer(STORED))
  await draw(<AiSettingsView settings={STORED} />)
  await choose('Model provider', 'Anthropic Claude')

  expect(field('Endpoint URL').value).toBe('https://api.anthropic.com')
})

test('a model found by the test can be taken over', async () => {
  const seen = answerWith(answer({ ok: true, message: 'Connected', models: ['small', 'large'] }))
  await draw(<AiSettingsView settings={STORED} />)
  await press('Test connection')
  await press('large')

  expect(seen[0]).toMatchObject({ method: 'post', url: '/admin/ai/test' })
  expect(field('Model name').value).toBe('large')
})

test('a refused save keeps what was typed, a failed test says so', async () => {
  answerWith(() => ({ status: 422, data: '{}' }))
  const page = await draw(<AiSettingsView settings={STORED} />)
  await type('Model name', 'other')
  await press('Save settings')
  await press('Test connection')

  expect(field('Model name').value).toBe('other')
  expect(page.textContent).toContain('Request failed. Check your AI provider settings.')
})
