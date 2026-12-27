import { documentLanguage } from './documentLanguage'
import { resolvedTheme } from '../theme'
import { pluginColors } from './pluginColors'

const MEASURES = [
  'primary-hover', 'destructive-hover', 'font-sans', 'font-mono', 'spacing', 'spacing-control', 'spacing-dense', 'spacing-row', 'spacing-toolbar',
  ...['xs', 'sm', 'base', 'md', 'lg', 'xl'].flatMap((size) => [`text-${size}`, `text-${size}--line-height`]),
  'radius-sm', 'radius-md', 'radius-lg', 'shadow-xs', 'shadow-raised', 'shadow-md',
]

export type SurfaceTheme = { dark: boolean; locale: string; tokens: Record<string, string> }
export type SurfaceFont = { family: string; style: string; weight: string; unicodeRange?: string; bytes: ArrayBuffer }

export function surfaceTheme(): SurfaceTheme {
  const styles = getComputedStyle(document.documentElement)
  const colors = Object.entries(pluginColors(styles)).map(([name, value]) => [name.replace('--color-', ''), value])
  const measures = MEASURES.map((name) => [name, styles.getPropertyValue(`--${name}`).trim()]).filter(([, value]) => value !== '')
  const tokens = Object.fromEntries([...colors, ...measures])
  return { dark: resolvedTheme() === 'dark', locale: documentLanguage(), tokens }
}

export function watchSurfaceTheme(changed: (theme: SurfaceTheme) => void): () => void {
  const observer = new MutationObserver(() => changed(surfaceTheme()))
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'style', 'lang'] })
  return () => observer.disconnect()
}
