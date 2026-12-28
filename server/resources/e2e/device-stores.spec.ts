import type { Page } from '@playwright/test'
import { expect, test } from './fixtures'
import { ADMIN, endSignIn, signIn, xsrf } from './helpers'

test.use({ world: 'device-stores' })

const PARTS = ['stores', 'bound', 'usage', 'values', 'about']

type SignIn = { person: number; mark: string; keptUntil: number }

async function here(page: Page): Promise<SignIn> {
  const answer = await page.request.post('/device-stores', { headers: { 'x-xsrf-token': await xsrf(page) }, data: { signIns: [], apps: [] } })
  const { signIn: found }: { signIn: SignIn } = await answer.json()
  return found
}

const keep = (page: Page, { person, mark, keptUntil }: SignIn) =>
  page.evaluate(
    ({ parts, person, mark, keptUntil }) =>
      new Promise<void>((resolve, reject) => {
        const opening = indexedDB.open('acloud-device', 1)
        opening.onupgradeneeded = () => parts.forEach((part) => opening.result.createObjectStore(part))
        opening.onerror = () => reject(opening.error)
        opening.onsuccess = () => {
          const writing = opening.result.transaction(parts, 'readwrite')
          writing.objectStore('stores').put({ person, app: 'probe', epoch: 'one', installed: 1 }, [person, 'probe'])
          writing.objectStore('bound').put({ signIn: mark, keptUntil }, [person, 'probe'])
          writing.objectStore('values').put({ bytes: new ArrayBuffer(8) }, [person, 'probe', 'one', 'a'])
          writing.oncomplete = () => {
            opening.result.close()
            document.cookie = `acloud_kept_${person}_probe=1; path=/; max-age=1000; samesite=strict`
            resolve()
          }
        }
      }),
    { parts: PARTS, person, mark, keptUntil },
  )

const held = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<number>((resolve) => {
        const opening = indexedDB.open('acloud-device', 1)
        opening.onsuccess = () => {
          const reading = opening.result.transaction(['stores', 'values'])
          const counts = [reading.objectStore('stores').count(), reading.objectStore('values').count()]
          reading.oncomplete = () => {
            opening.result.close()
            resolve(counts.reduce((sum, { result }) => sum + result, 0))
          }
        }
      }),
  )

const signInPage = async (page: Page) => {
  await page.goto('/login')
  await expect(page.getByLabel('Username or email')).toBeVisible()
}

test('signing out empties what apps kept on this device', async ({ page }) => {
  await signIn(page)
  await keep(page, await here(page))
  expect(await held(page)).toBe(2)

  await page.getByRole('button', { name: new RegExp(ADMIN.name) }).first().click()
  await page.getByRole('menuitem', { name: 'Sign out' }).click()

  await expect(page.getByLabel('Username or email')).toBeVisible()
  expect(await held(page)).toBe(0)
  expect((await page.context().cookies()).filter(({ name }) => name.startsWith('acloud_kept_'))).toEqual([])
})

test('a session that ran out keeps it, and one that was ended empties it when a page opens next', async ({ page, browser, cloud }) => {
  await page.context().clearCookies()
  await signIn(page)
  await keep(page, await here(page))
  const elsewhere = await browser.newContext({ baseURL: cloud.url, storageState: await page.context().storageState() })

  await page.context().clearCookies({ name: /^(?!acloud_kept_)/ })
  await signInPage(page)
  expect(await held(page)).toBe(2)

  await endSignIn(await elsewhere.newPage())
  await signInPage(page)
  expect(await held(page)).toBe(0)
  await elsewhere.close()
})
