import type { Page } from '@playwright/test'

export const sentBy = (page: Page): string[] => {
  const sent: string[] = []
  page.on('request', (request) => {
    if (request.method() !== 'GET' && new URL(request.url()).pathname.startsWith('/apps/')) sent.push(`${request.method()} ${new URL(request.url()).pathname}`)
  })
  return sent
}
