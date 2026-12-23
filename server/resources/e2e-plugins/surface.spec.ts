import { expect, test, type Page } from '@playwright/test'
import { startSink, type Sink } from './servers.ts'
import { enter, requestLog } from './shell.ts'

let sink: Sink

test.beforeAll(async () => {
  sink = await startSink()
})

test.afterAll(async () => {
  await sink.close()
})

test.beforeEach(async ({ page }) => {
  await enter(page)
  sink.hits.length = 0
})

const drawing = (page: Page) => page.frameLocator('iframe[title="Drawing"]')

const firstPicture = (page: Page): Promise<number> =>
  page.evaluate(() => Math.round(performance.getEntriesByName('surface:editor').at(-1)?.duration ?? -1))

test('a surface draws itself and talks with its page', async ({ page }, info) => {
  await page.goto('/apps/easel')
  const inside = drawing(page)
  await expect(inside.getByRole('heading', { name: 'Editing A letter' })).toBeVisible()
  await expect.poll(() => firstPicture(page)).toBeGreaterThan(0)

  const body = inside.getByRole('textbox', { name: 'Body' })
  await body.click()
  await page.keyboard.type('Dear Lea, this is typed.')
  await body.press('ControlOrMeta+a')
  await page.keyboard.insertText('Grüße ')
  await page.keyboard.type('にほん')
  await inside.getByRole('button', { name: 'Say' }).click()
  await expect(page.getByText('said "Grüße にほん"')).toBeVisible()
  await inside.getByRole('button', { name: 'Engine' }).click()
  await expect(page.getByText('engine "Editing worker"')).toBeVisible()
  await inside.getByRole('button', { name: 'Read' }).click()
  await expect(page.getByText('read "a sample letter"')).toBeVisible()
  await inside.getByRole('button', { name: 'Store' }).click()
  await expect(page.getByText('stored "u1"')).toBeVisible()
  await inside.getByRole('button', { name: 'Font' }).click()
  await expect(page.getByText('font "loaded of 4"')).toBeVisible()
  await page.getByRole('button', { name: 'Greet the surface' }).click()
  await expect(inside.getByRole('heading', { name: 'greet: from the page' })).toBeVisible()

  await body.click()
  await page.keyboard.type('measured keys for the delay', { delay: 40 })
  await inside.getByRole('button', { name: 'Delays' }).click()
  const line = await page.getByText(/^delays \[/).textContent()
  const delays: number[] = JSON.parse(line?.slice('delays '.length) ?? '[]')
  const sorted = delays.toSorted((left, right) => left - right)
  const median = sorted[Math.floor(sorted.length / 2)] ?? -1
  console.log(`${info.project.name}: first picture ${await firstPicture(page)} ms, key to drawing median ${median} ms, worst ${sorted.at(-1)} ms`)
  expect(median).toBeLessThan(50)
  await page.screenshot({ path: `test-results/surface-${info.project.name}.png` })
})

test('theme and shortcuts of the shell reach a surface', async ({ page }, info) => {
  await page.goto('/apps/easel')
  const inside = drawing(page)
  await expect(inside.getByRole('heading', { name: 'Editing A letter' })).toBeVisible()
  const dark = () => inside.locator('html').evaluate((root) => root.classList.contains('dark'))
  expect(await dark()).toBe(false)
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect.poll(dark).toBe(true)
  await page.screenshot({ path: `test-results/surface-dark-${info.project.name}.png` })
  await inside.getByRole('textbox', { name: 'Body' }).click()
  await page.keyboard.press('ControlOrMeta+k')
  await expect(page.getByRole('dialog')).toBeVisible()
})

test('a hostile surface reaches neither the cloud nor the network', async ({ page, browserName }) => {
  const core = new URL(test.info().project.use.baseURL ?? '').origin
  await page.goto(`/apps/easel/hostile?sink=${encodeURIComponent(sink.http)}&core=${encodeURIComponent(core)}`)
  const line = page.getByText(/^found \{/)
  await expect(line).toBeVisible({ timeout: 60_000 })
  const found: Record<string, string> = JSON.parse((await line.textContent())?.slice('found '.length) ?? '{}')
  console.log(JSON.stringify(found))
  for (const name of ['parent', 'top', 'storage', 'fetchSink', 'fetchCore', 'otherPlugin', 'childGlobals']) expect(found[name], name).toMatch(/refused|pending/)
  for (const name of ['image', 'script', 'import', 'socket']) expect(found[name], name).toMatch(/refused/)
  expect(found.cookie).toMatch(/^$|refused/)
  expect(found.peer).toBe('undefined')
  expect(found.userMedia).toMatch(/refused/)
  expect(new URL(page.url()).pathname).toBe('/apps/easel/hostile')
  expect((await requestLog(page)).filter((entry) => entry.includes('probe'))).toEqual([])

  await page.getByRole('button', { name: 'Greet the surface' }).click()
  if (browserName === 'firefox') await expect(drawing(page).locator('body')).toBeAttached()
  else await expect(page.getByRole('alert')).toBeVisible()
  await page.waitForTimeout(1000)
  expect(sink.hits.filter((hit) => hit !== 'tcp connection')).toEqual([])
})
