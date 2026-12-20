import { useEffect, type RefObject } from 'react'

const colors = [
  'background', 'foreground', 'primary', 'primary-foreground', 'muted', 'muted-foreground',
  'border', 'sidebar', 'card', 'input', 'selected', 'selected-foreground', 'accent',
  'destructive', 'signal-green', 'signal-blue', 'signal-red', 'signal-amber', 'signal-violet',
  'subtle-foreground', 'ring', 'popover', 'popover-foreground', 'card-foreground', 'accent-foreground',
  'signal-gray', 'signal-indigo', 'signal-orange', 'signal-teal', 'signal-pink', 'destructive-foreground',
]

export function pluginColors(styles: Pick<CSSStyleDeclaration, 'getPropertyValue'>) {
  const tokens: Record<string, string> = {}
  for (const name of colors) {
    const value = styles.getPropertyValue('--' + name).trim() || styles.getPropertyValue('--color-' + name).trim()
    if (value) tokens[name === 'subtle-foreground' ? '--color-subtle' : '--color-' + name] = value
  }
  return tokens
}

export function usePluginTheme(frame: RefObject<HTMLIFrameElement | null>) {
  const pushTheme = () => {
    const tokens = pluginColors(getComputedStyle(document.documentElement))
    frame.current?.contentWindow?.postMessage({ type: 'acloud:theme', tokens }, '*')
  }

  useEffect(() => {
    const observer = new MutationObserver(pushTheme)
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'data-theme', 'style'] })
    return () => observer.disconnect()
  })

  return pushTheme
}
