import type { Page } from '@playwright/test'
import { expect, SIGNED_OUT, test } from './fixtures'
import { signIn } from './helpers'
import { installProbe, openProbeShelf } from './support/probe'
import type { Shelf } from './support/shelf'

test.use({ actionTimeout: 30_000, world: 'about' })

let shelf: Shelf

test.beforeAll(async () => {
  test.setTimeout(600_000)
  shelf = await openProbeShelf()
})

test.afterAll(() => shelf.close())

async function textBehind(page: Page, link: string): Promise<string> {
  const opened = page.waitForEvent('popup')
  await page.getByRole('link', { name: link, exact: true }).click()
  const text = await opened
  await expect(text.locator('body')).not.toBeEmpty()
  const content = await text.locator('body').innerText()
  await text.close()
  return content
}

test('a guest and a signed-in person read about the software and its licences', async ({ page, browser, baseURL, person }) => {
  test.setTimeout(300_000)

  await test.step('an administrator installs one app', async () => {
    await signIn(page)
    await installProbe(page, shelf)
  })

  const context = await browser.newContext({ baseURL, locale: 'en-US', storageState: SIGNED_OUT })
  const visitor = await context.newPage()

  await test.step('without an account', async () => {
    await visitor.goto('/login')
    await visitor.getByRole('link', { name: 'About a.cloud' }).click()
    await expect(visitor.getByRole('heading', { name: 'About a.cloud' })).toBeVisible()
    await expect(visitor.getByText(/^\d+\.\d+\.\d+/)).toBeVisible()
    await expect(visitor.getByRole('link', { name: 'Source code of this version' })).toHaveAttribute('href', /^https:/)
    await expect(visitor.getByText('Your apps')).toHaveCount(0)
    expect(await textBehind(visitor, 'Open source licences')).toContain('Mozilla Public License Version 2.0')
  })

  await test.step('signed in with one app', async () => {
    await signIn(visitor, person.login, person.password)
    await visitor.goto('/about')
    await expect(visitor.getByText('Your apps')).toBeVisible()
    await visitor.screenshot({ path: test.info().outputPath('about.png') })
    expect(await textBehind(visitor, 'Licences of Page probe')).toMatch(/\nserde \d/)
  })

  await context.close()
})
