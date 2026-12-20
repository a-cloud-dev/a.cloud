import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { APP_LOGOS, AppIcon, appLogoUrl, PluginLogo, pluginLogoUrl } from './icons'

describe('app brand marks', () => {
  it('uses a distinct image for every app while preserving the original native plugin art', () => {
    const urls = Object.keys(APP_LOGOS).map(appLogoUrl)
    expect(urls.every(Boolean)).toBe(true)
    expect(new Set(urls).size).toBe(urls.length)
    expect(appLogoUrl('wiki')).toBe('/suite-plugins/wiki/assets/icon.svg')
    expect(appLogoUrl('projects')).toBe('/suite-plugins/projects/assets/icon.svg')
    expect(renderToStaticMarkup(<AppIcon app="store" size={32} />)).toMatch(/<img .*alt="" width="32" height="32"/)
  })

  it('honors a supplied plugin mark and shows initials for a plugin without artwork', () => {
    expect(pluginLogoUrl('files', '/branding/custom.svg', true)).toBe('/branding/custom.svg')
    expect(pluginLogoUrl('files', null, true)).toBe(appLogoUrl('files'))
    expect(pluginLogoUrl('files')).toBeUndefined()
    expect(pluginLogoUrl('__proto__', null, true)).toBeUndefined()
    const html = renderToStaticMarkup(<PluginLogo id="acme" name="Équipe" />)
    expect(html).toContain('aria-hidden="true"')
    expect(html).toContain('data-logo-kind="placeholder"')
    expect(html).toContain('>É</span>')
  })
})
