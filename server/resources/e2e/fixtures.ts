import { test as base, type Browser, type BrowserContextOptions } from '@playwright/test'
import { resolve } from 'node:path'
import { startServer, type RealServer } from '../../scripts/real-server'
import { completeSetup, createPerson, unique, type Person } from './helpers'

const LOGS = resolve(import.meta.dirname, '../../test-results/servers')

export const SIGNED_OUT = { cookies: [], origins: [] }

type Session = Exclude<BrowserContextOptions['storageState'], string | undefined>
type Cloud = RealServer & { admin: Session }
type TestFixtures = { person: Person }
type WorkerFixtures = { world: string; cloud: Cloud }

async function firstAdmin(browser: Browser, baseURL: string): Promise<Session> {
  const context = await browser.newContext({ baseURL, locale: 'en-US', storageState: SIGNED_OUT })
  await completeSetup(await context.newPage())
  const session = await context.storageState()
  await context.close()
  return session
}

export const EMPTY_WORLD = 'empty'

export const test = base.extend<TestFixtures, WorkerFixtures>({
  world: ['shared', { option: true, scope: 'worker' }],
  cloud: [
    async ({ browser, world }, use) => {
      const server = await startServer(LOGS)
      try {
        await use({ ...server, admin: world === EMPTY_WORLD ? SIGNED_OUT : await firstAdmin(browser, server.url) })
      } finally {
        await server.stop()
      }
    },
    { scope: 'worker', timeout: 180_000 },
  ],
  baseURL: async ({ cloud }, use) => use(cloud.url),
  storageState: async ({ cloud }, use) => use(cloud.admin),
  person: async ({ cloud, playwright }, use) => {
    const admin = await playwright.request.newContext({ baseURL: cloud.url, storageState: cloud.admin })
    const person = { login: unique('person').replace(' ', '-'), name: 'Pia Person', password: 'a-password-of-her-own' }
    await createPerson(admin, person)
    await admin.dispose()
    await use(person)
  },
})

export { expect } from '@playwright/test'
