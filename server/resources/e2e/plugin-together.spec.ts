import { expect, test, type BrowserContext, type Page } from '@playwright/test'
import { signIn, xsrf } from './helpers'

const SECOND = process.env.ACLOUD_SECOND_URL ?? ''
const REGISTRY = process.env.ACLOUD_LIVE_REGISTRY ?? ''
const KEY = process.env.ACLOUD_LIVE_REGISTRY_KEY ?? ''
const READER = { login: 'robin', password: 'another-horse-battery-staple', name: 'Robin Reader' }

test.use({ actionTimeout: 30_000 })
test.skip(process.env.E2E_REAL !== '1' || !REGISTRY || !SECOND, 'needs two instances of the real server and a registry with tests/fixtures/page-probe, built with an SDK that has live rooms')

async function install(page: Page): Promise<void> {
  await page.goto('/admin/store')
  await page.getByRole('tab', { name: /^Registries/ }).click()
  await page.getByLabel('Registry name').fill('Together')
  await page.getByLabel('Index URL').fill(`${REGISTRY}/index.json`)
  await page.getByLabel('Ed25519 public key (hex)').fill(KEY)
  await page.getByRole('button', { name: 'Add registry' }).click()
  await expect(page.getByText('Together', { exact: true })).toBeVisible()
  await page.getByRole('tab', { name: /^Plugin engine/ }).click()
  await page.getByRole('switch', { name: 'Trust components from Together' }).click()
  await expect(page.getByRole('switch', { name: 'Trust components from Together' })).toBeChecked()
  await page.goto('/store/apps/page-probe?install=true')
  await page.getByRole('dialog').getByRole('button', { name: /^Install/ }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
}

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
  const headers = { 'X-XSRF-TOKEN': (await xsrf(admin)) ?? '', Accept: 'application/json' }
  const created = await admin.request.post('/admin/users', { headers, maxRedirects: 0, data: { username: READER.login, displayName: READER.name, email: null, password: READER.password, isAdmin: false, quotaBytes: null } })
  expect(created.status()).toBeLessThan(400)
  const page = await context.newPage()
  await signIn(page, READER.login, READER.password)
  await admin.goto('/admin/users')
  const data = await admin.evaluate(() => JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}'))
  const found = data.props.users.find((user: { username: string }) => user.username === READER.login)
  return { page, id: Number(found.id) }
}

test('two people write in one paragraph on two instances', async ({ page, browser }) => {
  test.setTimeout(600_000)
  const failures: string[] = []
  page.on('pageerror', (error) => failures.push(error.message))
  await signIn(page)
  await install(page)
  await page.goto('/apps/page-probe')
  await page.getByLabel('Title').fill('Together')
  await page.getByRole('button', { name: 'Add' }).click()
  await page.getByRole('link', { name: 'Together', exact: true }).click()
  await expect(page).toHaveURL(/\/apps\/page-probe\/\d+$/)
  const path = new URL(page.url()).pathname

  const context = await browser.newContext({ baseURL: SECOND, locale: 'en-US', storageState: { cookies: [], origins: [] } })
  const other = await reader(context, page)
  other.page.on('pageerror', (error) => failures.push(error.message))
  const share = async (action: string) => {
    const headers = { 'X-XSRF-TOKEN': (await xsrf(page)) ?? '', 'X-Inertia': 'true', Accept: 'application/json' }
    const answer = await page.request.post(`${path}/readers/${other.id}${action}`, { headers, maxRedirects: 0 })
    expect(answer.status()).toBeLessThan(400)
  }
  await share('')

  await open(page, path)
  await open(other.page, `${SECOND}${path}`)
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
    await context.setOffline(true)
    await other.page.keyboard.type('offline words ')
    await page.keyboard.type('meanwhile ')
    await other.page.waitForTimeout(3000)
    await context.setOffline(false)
    await same(page, other.page)
    await expect(editor(page)).toContainText('offline words')
    await expect(editor(other.page)).toContainText('meanwhile')
  })

  await test.step('undo takes back only the own words', async () => {
    await page.keyboard.press('End')
    await page.keyboard.type(' mine')
    await page.waitForTimeout(800)
    await other.page.keyboard.press('End')
    await other.page.keyboard.type(' theirs')
    await same(page, other.page)
    await page.keyboard.press('ControlOrMeta+z')
    await expect(editor(page)).not.toContainText(' mine')
    await expect(editor(page)).toContainText('theirs')
  })

  await test.step('writing is withdrawn in the middle of typing', async () => {
    const typing = other.page.keyboard.type('one two three four five six seven eight nine ten', { delay: 100 })
    await other.page.waitForTimeout(1000)
    await share('/only')
    await expect(editor(other.page)).toHaveAttribute('contenteditable', 'false', { timeout: 15_000 })
    await typing
    await editor(page).click()
    await page.keyboard.press('End')
    await page.keyboard.type(' after')
    await expect(editor(other.page)).toContainText('after')
    await other.page.screenshot({ path: test.info().outputPath('reader.png') })
    await expect(editor(page)).not.toContainText('nine ten')
  })

  await context.close()
  expect(failures).toEqual([])
})
