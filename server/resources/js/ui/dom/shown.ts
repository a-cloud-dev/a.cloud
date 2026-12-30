const HOW = { checkOpacity: true, checkVisibilityCSS: true }

export function isShown(element: Element | null): boolean {
  if (!element?.isConnected || !element.checkVisibility(HOW)) return false
  const { width, height } = element.getBoundingClientRect()
  return width > 0 && height > 0
}
