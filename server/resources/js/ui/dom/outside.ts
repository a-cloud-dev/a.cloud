import { leaveTo } from './leave'
import { openInTab } from './openTab'

export const targetOf = (href: string): string | undefined => (href.toLowerCase().startsWith('https:') ? '_blank' : undefined)

export function goOutside(href: string): void {
  if (targetOf(href)) openInTab(href)
  else leaveTo(href)
}
