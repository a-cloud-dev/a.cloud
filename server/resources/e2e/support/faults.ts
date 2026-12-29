import type { Page } from '@playwright/test'

const LEFT_WHILE_LOADING = /HttpNetworkError: Network error|Importing a module script failed/

export function faultsOf(page: Page, faults: string[] = []): string[] {
  page.on('pageerror', ({ name, message }) => {
    const said = message.startsWith(name) ? message : `${name}: ${message}`
    if (!LEFT_WHILE_LOADING.test(said)) faults.push(said)
  })
  return faults
}
