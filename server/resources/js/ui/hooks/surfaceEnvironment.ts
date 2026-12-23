import { documentLanguage } from './documentLanguage'
import { resolvedTheme } from './theme'
import { pluginColors } from './usePluginTheme'

export type SurfaceTheme = { dark: boolean; locale: string; tokens: Record<string, string> }
export type SurfaceFont = { family: string; style: string; weight: string; unicodeRange?: string; bytes: ArrayBuffer }

export function surfaceTheme(): SurfaceTheme {
  const colors = pluginColors(getComputedStyle(document.documentElement))
  const tokens = Object.fromEntries(Object.entries(colors).map(([name, value]) => [name.replace('--color-', ''), value]))
  return { dark: resolvedTheme() === 'dark', locale: documentLanguage(), tokens }
}

export function watchSurfaceTheme(changed: (theme: SurfaceTheme) => void): () => void {
  const observer = new MutationObserver(() => changed(surfaceTheme()))
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'style', 'lang'] })
  return () => observer.disconnect()
}
