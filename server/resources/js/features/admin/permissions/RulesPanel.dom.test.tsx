import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import type { IamRuleView } from '@/types/api'
import { answerErrors, answerWith, control, draw, field, press, startPage, type } from '@/test-page'
import type { Data } from './model'
import { RulesPanel } from './RulesPanel'

const RULE: IamRuleView = { id: 2, name: 'No links', description: '', effect: 'deny', actions: ['files.share.link'], principal: null, scope: null, condition: 'always', conditionRole: null, enabled: false, builtIn: false, builtinKey: null, createdAt: 1, updatedAt: 1 }
const SENT = { name: 'No links', description: null, effect: 'deny', actions: ['files.share.link'], principal: null, scope: null, condition: 'always', conditionRole: null }

const DATA: Data = {
  catalogue: {
    actions: [{ id: 'files.share.link', app: 'site', area: 'Files', summary: 'Create links', grantable: true }],
    apps: [{ app: 'site', label: 'Site', resourceKinds: ['system'], roles: [] }],
  },
  rules: [RULE],
  resources: [],
  people: [],
  groups: [],
}

beforeEach(startPage)

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)))
const dialog = () => document.querySelector('[role="dialog"]')

async function save() {
  await act(async () => dialog()?.querySelector<HTMLElement>('button[type="submit"]')?.click())
  await settle()
}

test('the switch of a rule sends the whole rule', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<RulesPanel data={DATA} highlight={null} />)
  await act(async () => document.querySelector<HTMLElement>('[role="switch"]')?.click())
  await settle()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/iam/rules/2'), data: { ...SENT, enabled: true } })
})

test('a new rule cannot be sent without an action', async () => {
  await draw(<RulesPanel data={DATA} highlight={null} />)
  await press('New rule')
  await type('Name', 'Nothing yet')

  expect(control('Save rule').hasAttribute('disabled')).toBe(true)
})

test('a changed rule is sent and the dialog closes', async () => {
  const seen = answerWith(() => answerErrors({}))
  await draw(<RulesPanel data={DATA} highlight={2} />)
  await press('Edit No links')
  await type('Name', ' No public links ')
  await save()

  expect(seen[0]).toMatchObject({ method: 'put', url: expect.stringContaining('/admin/iam/rules/2'), data: { ...SENT, name: 'No public links', enabled: false } })
  expect(dialog()).toBeNull()
})

test('a refused rule stays open and shows each error, also one without a field', async () => {
  answerWith(() => answerErrors({ name: 'taken by another rule', effect: 'invalid' }))
  await draw(<RulesPanel data={DATA} highlight={2} />)
  await press('Edit No links')
  await save()

  const alerts = [...(dialog()?.querySelectorAll('[role="alert"]') ?? [])].map((alert) => alert.textContent)
  expect(alerts).toHaveLength(2)
  expect(alerts).toContain('This value is not valid')
  expect(field('Name').value).toBe('No links')
})
