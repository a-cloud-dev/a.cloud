export function openInTab(url: string): void {
  window.open(url, '_blank', 'noopener,noreferrer')
}

export const shownAddress = (): string => location.href
