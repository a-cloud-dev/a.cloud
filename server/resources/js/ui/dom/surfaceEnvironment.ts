import { translatorFor } from '@/i18n'
import { getLocale } from '@/i18n/locale'
import { documentLanguage } from './documentLanguage'
import { resolvedTheme } from '../theme'
import { pluginColors } from './pluginColors'

const MEASURES = [
  'primary-hover', 'destructive-hover', 'font-sans', 'font-mono', 'spacing', 'spacing-control', 'spacing-dense', 'spacing-row', 'spacing-toolbar',
  ...['xs', 'sm', 'base', 'md', 'lg', 'xl'].flatMap((size) => [`text-${size}`, `text-${size}--line-height`]),
  'radius-sm', 'radius-md', 'radius-lg', 'shadow-xs', 'shadow-raised', 'shadow-md',
]

const WORDS = ['selection.actions', 'selection.clear', 'selection.count.one', 'selection.count.other', 'selection.all', 'selection.more'] as const

export type SurfaceTheme = { dark: boolean; locale: string; tokens: Record<string, string>; words: Record<string, string> }
export type SurfaceFont = { family: string; style: string; weight: string; unicodeRange?: string; bytes: ArrayBuffer }

export function surfaceTheme(): SurfaceTheme {
  const styles = getComputedStyle(document.documentElement)
  const colors = Object.entries(pluginColors(styles)).map(([name, value]) => [name.replace('--color-', ''), value])
  const measures = MEASURES.map((name) => [name, styles.getPropertyValue(`--${name}`).trim()]).filter(([, value]) => value !== '')
  const tokens = Object.fromEntries([...colors, ...measures])
  const say = translatorFor(getLocale())
  const words = Object.fromEntries(WORDS.map((key) => [key, say(key)]))
  return { dark: resolvedTheme() === 'dark', locale: documentLanguage(), tokens, words }
}

export function watchSurfaceTheme(changed: (theme: SurfaceTheme) => void): () => void {
  const observer = new MutationObserver(() => changed(surfaceTheme()))
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'style', 'lang'] })
  return () => observer.disconnect()
}
