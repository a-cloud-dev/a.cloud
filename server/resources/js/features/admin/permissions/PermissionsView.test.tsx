import { renderToStaticMarkup } from 'react-dom/server'
import { http } from '@inertiajs/react'
import type { HttpRequestConfig } from '@inertiajs/core'
import { afterEach, expect, test } from 'vitest'
import { httpApi } from '@/http/client'
import type { IamAccessCheckView, IamCatalogueView, IamRuleView, IamWhoCanEntry } from '@/types/api'
import { DecisionSteps, VerdictChip } from './DecisionSteps'
import { requestOf, draftOf, type Data } from './model'
import { RolesPanel } from './RolesPanel'
import { RulesPanel } from './RulesPanel'
import { sentence } from './ruleText'
import { translatorFor } from '@/i18n'

const CATALOGUE: IamCatalogueView = {
  actions: [
    { id: 'files.share.link', app: 'site', area: 'Files', summary: 'Create links that anyone with the address can open', grantable: true },
    { id: 'files.node.share', app: 'files', area: 'Files', summary: 'Share a file or folder with others', grantable: true },
  ],
  apps: [
    { app: 'site', label: 'Site', resourceKinds: ['system'], roles: [{ name: 'user', level: 1, summary: 'A normal account.', actions: ['files.share.link'] }] },
    { app: 'files', label: 'Files', resourceKinds: ['node'], roles: [{ name: 'full', level: 3, summary: 'Everything.', actions: ['files.node.share'] }] },
  ],
}

const BUILT_IN: IamRuleView = { id: 1, name: 'Only full access may share', description: '', effect: 'deny', actions: ['files.node.share'], principal: null, scope: null, condition: 'role_below', conditionRole: 'full', enabled: true, builtIn: true, builtinKey: 'files.share-full-only', createdAt: 1, updatedAt: 1 }
const GUESTS: IamRuleView = { id: 2, name: 'No links for guests', description: 'Guests stay inside', effect: 'deny', actions: ['files.share.link'], principal: { kind: 'group', id: 7 }, scope: null, condition: 'always', conditionRole: null, enabled: false, builtIn: false, builtinKey: null, createdAt: 1, updatedAt: 1 }

const DATA: Data = {
  catalogue: CATALOGUE,
  rules: [BUILT_IN, GUESTS],
  resources: [{ kind: 'system', id: 0, label: 'The whole cloud' }],
  people: [{ id: 5, username: 'mia', displayName: 'Mia Member' }],
  groups: [{ id: 7, name: 'Guests', memberCount: 2 }],
}

const DENIED: IamAccessCheckView = {
  user: { id: 5, username: 'mia', displayName: 'Mia Member' },
  resource: { kind: 'system', id: 0 },
  resourceLabel: 'The whole cloud',
  action: 'files.share.link',
  decision: { allowed: false, hidden: false, role: 'user', summary: 'The rule No links for guests denies this', steps: [{ source: 'role', verdict: 'allow', detail: 'The role user includes this action', ruleId: null }, { source: 'rule', verdict: 'deny', detail: 'Denied by a rule', ruleId: 2 }] },
}
const WHO: IamWhoCanEntry[] = [{ user: DENIED.user, decision: { ...DENIED.decision, allowed: true, summary: 'Allowed' } }]

const original = http.getClient()

afterEach(() => http.setClient(original))

function serve(replies: Record<string, unknown>): HttpRequestConfig[] {
  const seen: HttpRequestConfig[] = []
  http.setClient({
    request: async (config) => {
      seen.push(config)
      const reply = replies[`${config.method} ${config.url}`]
      return { status: reply === undefined ? 204 : 200, data: reply === undefined ? '' : JSON.stringify(reply), headers: {} }
    },
  })
  return seen
}

test('the permissions page explains roles, lists the rules, and answers can-do and who-can', async () => {
  const seen = serve({ 'post /admin/iam/check': DENIED, 'post /admin/iam/who-can': WHO, 'put /admin/iam/rules/2': { ...GUESTS, enabled: true } })

  const roles = renderToStaticMarkup(<RolesPanel catalogue={CATALOGUE} />)
  expect(roles).toContain('How access is decided')
  expect(roles).toContain('Everything including sharing')
  expect(roles).toContain('Share a file or folder with others')

  const rules = renderToStaticMarkup(<RulesPanel data={DATA} highlight={null} />)
  expect(rules).toContain('Only full access may share')
  expect(rules).toContain('Built-in')
  expect(rules).toContain('Guests')
  expect(rules.match(/role="switch"/g)).toHaveLength(2)
  expect(rules.match(/aria-label="Delete /g)).toHaveLength(1)

  const t = translatorFor('en')
  expect(sentence(t, DATA, draftOf(GUESTS, DATA))).toBe('Deny Group Guests: Create links that anyone with the address can open. Applies to All of Site.')

  await httpApi.updateIamRule(2, requestOf({ ...draftOf(GUESTS, DATA), enabled: true }))
  expect(seen[0]).toMatchObject({ method: 'put', url: '/admin/iam/rules/2', data: { enabled: true, principal: { kind: 'group', id: 7 }, condition: 'always', conditionRole: null } })

  const answer = await httpApi.checkAccess({ userId: 5, action: 'files.share.link', resource: { kind: 'system', id: 0 } })
  const verdict = renderToStaticMarkup(
    <>
      <VerdictChip decision={answer.decision} />
      <DecisionSteps decision={answer.decision} data={DATA} onRule={() => undefined} />
    </>,
  )
  expect(verdict).toContain('Denied')
  expect(verdict).toContain('The role user includes this action')
  expect(verdict).toContain('Rule: No links for guests')

  const who = await httpApi.whoCan({ action: 'files.share.link', resource: { kind: 'system', id: 0 } })
  expect(who).toHaveLength(1)
  expect(renderToStaticMarkup(<VerdictChip decision={at(who).decision} />)).toContain('Allowed')
  expect(seen.map((request) => `${request.method} ${request.url}`)).toEqual(['put /admin/iam/rules/2', 'post /admin/iam/check', 'post /admin/iam/who-can'])
})

function at<T>(items: T[]): T {
  const item = items[0]
  if (item === undefined) throw new Error('missing fixture')
  return item
}
