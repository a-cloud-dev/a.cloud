import { execFileSync } from 'node:child_process'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { ADMIN, unique } from './helpers'
import { DATABASE } from './support/longRoom'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

const composerOf = (page: Page): Locator => page.getByRole('dialog', { name: 'Compose' })

test.beforeAll(() => {
  execFileSync('psql', [DATABASE, '-v', 'ON_ERROR_STOP=1', '-c', `INSERT INTO mail_domains (name, created_at) VALUES ('keys.example', 0) ON CONFLICT DO NOTHING`])
  execFileSync('psql', [
    DATABASE,
    '-v',
    'ON_ERROR_STOP=1',
    '-c',
    `INSERT INTO mail_addresses (domain_id, local_part, user_id, kind, created_at) SELECT d.id, 'me', u.id, 'alias', 0 FROM mail_domains d, users u WHERE d.name = 'keys.example' AND u.username = '${ADMIN.login}' ON CONFLICT DO NOTHING`,
  ])
})

test.beforeEach(async ({ page }) => {
  await page.goto('/mail')
  await page.waitForLoadState('networkidle')
  await page.keyboard.press('c')
  await expect(composerOf(page)).toBeVisible()
})

test('the compose window keeps its text while the folder changes and while it is minimized', async ({ page }) => {
  const composer = composerOf(page)
  const subject = unique('Kept')
  await composer.getByLabel('Subject').fill(subject)
  await composer.getByLabel('Message').fill('Still here')
  await page.getByRole('link', { name: /^Sent/ }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Sent' })).toBeVisible()
  await expect(composer.getByLabel('Message')).toHaveValue('Still here')
  await composer.getByRole('button', { name: 'Minimize' }).click()
  await expect(composer.getByLabel('Message')).toHaveCount(0)
  await expect(composer.getByRole('heading', { name: subject })).toBeVisible()
  await composer.getByRole('button', { name: 'Enlarge' }).click()
  await expect(composer.getByLabel('Message')).toHaveValue('Still here')
  expect((await composer.boundingBox())?.width).toBeGreaterThan(1000)
})

test('Escape closes only what is on top and saves the draft', async ({ page }) => {
  const composer = composerOf(page)
  await composer.getByLabel('Subject').fill(unique('Escaped'))
  await composer.getByRole('button', { name: 'Attach from Files' }).click()
  const files = page.getByRole('dialog', { name: 'Attach from Files' })
  await expect(files).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(files).toBeHidden()
  await expect(composer).toBeVisible()
  await composer.getByLabel('Message').click()
  await page.keyboard.press('Escape')
  await expect(page.getByText('Draft saved').first()).toBeVisible()
  await expect(composer).toBeHidden()
})

test('formats change the selected text, a picture is inserted and Ctrl+Enter sends', async ({ page }) => {
  const composer = composerOf(page)
  const body = composer.getByLabel('Message')
  const subject = unique('Styled')
  await composer.getByLabel('To', { exact: true }).fill('me@keys.example')
  await composer.getByLabel('Subject').fill(subject)
  await body.fill('one\ntwo')
  await body.selectText()
  await composer.getByRole('button', { name: 'List' }).click()
  await expect(body).toHaveValue('- one\n- two')
  await expect(body).toBeFocused()
  await page.keyboard.press('Control+End')
  await page.keyboard.press('Enter')
  await composer.getByRole('button', { name: 'Italic' }).click()
  await expect(body).toBeFocused()
  await page.keyboard.type('soft')
  await expect(body).toHaveValue('- one\n- two\n*soft*')
  await page.keyboard.press('Control+End')
  await page.keyboard.press('Enter')
  page.once('dialog', (prompt) => void prompt.accept('https://example.test/plan'))
  await composer.getByRole('button', { name: 'Link' }).click()
  await expect(body).toHaveValue(/\[text\]\(https:\/\/example\.test\/plan\)/)
  await expect(body).toBeFocused()
  await page.keyboard.press('Control+End')
  await page.keyboard.press('Enter')
  const pixel = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')
  await composer.locator('input[type=file][accept]').setInputFiles({ name: 'dot.png', mimeType: 'image/png', buffer: pixel })
  await expect(body).toHaveValue(/!\[dot\.png\]\(inline:1\)/)
  await body.click()
  await page.keyboard.press('Control+Enter')
  await expect(composer).toBeHidden()
  await page.reload()
  await page.waitForLoadState('networkidle')
  await page.getByRole('button', { name: new RegExp(subject) }).first().click()
  const link = page.locator('article').getByRole('link', { name: 'text' })
  await expect(link).toHaveAttribute('rel', /noreferrer/)
  await expect(page.locator('article').getByText('two').last()).toBeVisible()
  await page.emulateMedia({ colorScheme: 'dark', media: 'print' })
  const colour = await link.evaluate((element) => getComputedStyle(element.ownerDocument.body).backgroundColor)
  expect(colour).toBe('rgb(255, 255, 255)')
})

test('on a phone the compose window fills the screen and a suggestion is picked with the keyboard', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const composer = composerOf(page)
  expect(await composer.boundingBox()).toMatchObject({ x: 0, y: 0, width: 390, height: 844 })
  const to = composer.getByLabel('To', { exact: true })
  await to.fill('someone@else.example, keys.exa')
  await expect(page.getByRole('option', { name: /me@keys\.example/ })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('option')).toHaveCount(0)
  await expect(composer).toBeVisible()
  await page.keyboard.type('m')
  await expect(page.getByRole('option', { name: /me@keys\.example/ })).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(to).toHaveValue(/^someone@else\.example, .*me@keys\.example>?, $/)
})
