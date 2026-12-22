import { expect, test } from 'vitest'
import { pluginAssetUrl, pluginTarget } from './pluginLinks'

test('a plugin may open pages of the suite', () => {
  for (const href of ['/files', '/files?select=4', '/files/folders/12', '/files/7/edit/tex', '/office/3', '/apps/forms/summary', '/wiki/pages/9', '/projects/ENG/issues/ENG-1', '/calendar']) {
    expect(pluginTarget(href)).toBe(href)
  }
})

test('a plugin cannot leave the site, sign out, download or start anything', () => {
  for (const href of [
    '//evil.example/x', '/\\evil.example', '/\t/evil.example', 'https://evil.example', 'javascript:alert(1)', 'files',
    '/logout', '/account/sso/x/link', '/auth/sso/x/redirect', '/files/1/content', '/files/archive', '/account/export.zip', '/admin/audit/export',
    '/plugin-assets/a/1/x.html', '/apps/forms/../../logout', '/apps/forms/%2e%2e/%2e%2e/logout', '/apps/forms%2f..%2flogout', '',
  ]) {
    expect(pluginTarget(href), href).toBeNull()
  }
})

test('a plugin asset URL stays inside the package', () => {
  expect(pluginAssetUrl('forms', '1.0.0', '/assets/form.html')).toBe('/plugin-assets/forms/1.0.0/assets/form.html')
  expect(pluginAssetUrl('forms', '1.0.0', '../../../files/1/content')).toBeNull()
  expect(pluginAssetUrl('..', '1.0.0', 'a.html')).toBeNull()
  expect(pluginAssetUrl('forms', '1.0.0', 'a\\b.html')).toBeNull()
})
