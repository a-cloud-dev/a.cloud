import type { BrowserContext, Page } from '@playwright/test'
import { SIGNED_OUT, expect, test } from './fixtures'
import { createPerson, signIn, xsrf } from './helpers'
import { faultsOf } from './support/faults'
import { installProbe, openProbeShelf } from './support/probe'
import type { Shelf } from './support/shelf'

const READER = { login: 'robin', password: 'another-horse-battery-staple', name: 'Robin Reader' }

test.use({ actionTimeout: 30_000, world: 'plugin-together' })

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(600_000)
  shelf = await openProbeShelf()
})

test.afterAll(() => shelf.close())

const editor = (page: Page) => page.locator('.ProseMirror')

async function open(page: Page, url: string): Promise<void> {
  await page.goto(url)
  await expect(editor(page)).toHaveAttribute('contenteditable', 'true', { timeout: 60_000 })
}

async function same(first: Page, second: Page): Promise<void> {
  const text = (page: Page) =>
    editor(page)
      .locator('p')
      .evaluateAll((paragraphs) =>
        paragraphs.map((paragraph) => {
          const walker = document.createTreeWalker(paragraph, NodeFilter.SHOW_TEXT)
          let words = ''
          for (let node = walker.nextNode(); node; node = walker.nextNode()) if (!node.parentElement?.closest('.ProseMirror-yjs-cursor')) words += node.textContent
          return words.replaceAll('\u2060', '')
        }),
      )
  const difference = async () => {
    const [one, two] = await Promise.all([text(first), text(second)])
    return one.join('\n') === two.join('\n') ? 'none' : `${one.join('\n')} | ${two.join('\n')}`
  }
  await expect.poll(difference, { timeout: 30_000 }).toBe('none')
}

async function reader(context: BrowserContext, admin: Page): Promise<{ page: Page; id: number }> {
  await createPerson(admin.request, READER)
  const page = await context.newPage()
  await signIn(page, READER.login, READER.password)
  await admin.goto('/admin/users')
  const data = await admin.evaluate(() => JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}'))
  const found = data.props.users.find((user: { username: string }) => user.username === READER.login)
  return { page, id: Number(found.id) }
}

test('two people write in one paragraph on two instances', async ({ page, browser, cloud }) => {
  test.setTimeout(600_000)
  await signIn(page)
  await installProbe(page, shelf)
  const second = await cloud.beside()
  await page.goto('/apps/page-probe')
  await page.getByLabel('Title').fill('Together')
  await page.getByRole('button', { name: 'Add' }).click()
  await page.getByRole('link', { name: 'Together', exact: true }).click()
  await expect(page).toHaveURL(/\/apps\/page-probe\/\d+$/)
  const path = new URL(page.url()).pathname

  const context = await browser.newContext({ baseURL: second.url, locale: 'en-US', storageState: SIGNED_OUT })
  const other = await reader(context, page)
  const share = async (action: string) => {
    const headers = { 'X-XSRF-TOKEN': (await xsrf(page)) ?? '', 'X-Inertia': 'true', Accept: 'application/json' }
    const answer = await page.request.post(`${path}/readers/${other.id}${action}`, { headers, maxRedirects: 0 })
    expect(answer.status()).toBeLessThan(400)
  }
  await other.page.goto('/apps/page-probe')
  await other.page.getByLabel('Title').fill('Own')
  await other.page.getByRole('button', { name: 'Add' }).click()
  await expect(other.page.getByRole('link', { name: 'Own', exact: true })).toBeVisible()
  await share('')

  await open(page, path)
  await open(other.page, `${second.url}${path}`)
  const failures: string[] = []
  for (const one of [page, other.page]) faultsOf(one, failures)
  await editor(page).click()
  await page.keyboard.type('start ')
  await same(page, other.page)

  await test.step('both type at once', async () => {
    await editor(other.page).click()
    await other.page.keyboard.press('End')
    await Promise.all([page.keyboard.type('alpha alpha alpha ', { delay: 30 }), other.page.keyboard.type('bravo bravo bravo ', { delay: 30 })])
    await same(page, other.page)
    await expect(editor(page)).toContainText('alpha')
    await expect(editor(page)).toContainText('bravo')
    await expect(page.locator('.ProseMirror-yjs-cursor')).toContainText(READER.name)
    await page.screenshot({ path: test.info().outputPath('together.png') })
  })

  await test.step('one goes offline, types and comes back', async () => {
    const failed = other.page.waitForEvent('requestfailed', (request) => request.url().endsWith('/ops'))
    await context.setOffline(true)
    await other.page.keyboard.type('offline words ')
    await page.keyboard.type('meanwhile ')
    await failed
    await context.setOffline(false)
    await same(page, other.page)
    await expect(editor(page)).toContainText('offline words')
    await expect(editor(other.page)).toContainText('meanwhile')
  })

  await test.step('undo takes back only the own words', async () => {
    await page.keyboard.press('End')
    await page.keyboard.type(' mine')
    await same(page, other.page)
    await other.page.keyboard.press('End')
    await other.page.keyboard.type(' theirs')
    await same(page, other.page)
    await page.keyboard.press('ControlOrMeta+z')
    await expect(editor(page)).not.toContainText(' mine')
    await expect(editor(page)).toContainText('theirs')
  })

  await test.step('writing is withdrawn in the middle of typing', async () => {
    let isWithdrawn = false
    const typing = (async () => {
      while (!isWithdrawn) await other.page.keyboard.type('and on ', { delay: 100 })
      await other.page.keyboard.type('nine ten', { delay: 100 })
    })()
    try {
      await expect(editor(page)).toContainText('and on')
      await share('/only')
      await expect(editor(other.page)).toHaveAttribute('contenteditable', 'false')
    } finally {
      isWithdrawn = true
    }
    await typing
    await editor(page).click()
    await page.keyboard.press('End')
    await page.keyboard.type(' after')
    await expect(editor(other.page)).toContainText('after')
    await other.page.screenshot({ path: test.info().outputPath('reader.png') })
    await expect(editor(page)).not.toContainText('nine ten')
  })

  await context.close()
  await second.stop()
  expect(failures).toEqual([])
})
