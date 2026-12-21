import { expect, test } from 'vitest'
import { bundleApps, bundles } from './bundleDefinitions'

test('bundles include only available official registry apps in bundle order', () => {
  const catalog = [
    { id: 'forms', registryId: 'official', builtin: false },
    { id: 'github-projects', registryId: 'other', builtin: false },
    { id: 'paperless-ngx', registryId: 'official', builtin: true },
  ]
  expect(bundleApps(bundles[1].apps, catalog).map((app) => app.id)).toEqual(['forms'])
})

test('all team bundles contain unique app identifiers', () => {
  expect(bundles.map((bundle) => bundle.id)).toEqual(['university', 'consulting', 'creative'])
  for (const bundle of bundles) expect(new Set(bundle.apps).size).toBe(bundle.apps.length)
})

test('university bundles collaboration and academic writing', () => {
  expect(bundles[0].apps).toEqual(expect.arrayContaining(['tex', 'references', 'wiki', 'projects', 'docs-editor']))
})
