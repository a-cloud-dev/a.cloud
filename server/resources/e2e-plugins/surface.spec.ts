import { expect, test, type Download, type Page } from '@playwright/test'
import { startSink, type Sink } from './servers.ts'
import { enter, requestLog } from './shell.ts'

let sink: Sink

async function text(download: Download): Promise<string> {
  const chunks: Buffer[] = []
  for await (const chunk of await download.createReadStream()) chunks.push(Buffer.from(chunk))
  return Buffer.concat(chunks).toString()
}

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

test('a form inside a surface answers the Enter key and its button', async ({ page }) => {
  await page.goto('/apps/easel')
  const inside = drawing(page)
  const answer = inside.getByRole('textbox', { name: 'Answer' })
  await answer.fill('by key')
  await answer.press('Enter')
  await expect(page.getByText('replied "by key"')).toBeVisible()
  await answer.fill('by button')
  await inside.getByRole('button', { name: 'Reply' }).click()
  await expect(page.getByText('replied "by button"')).toBeVisible()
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

test('the page hands the keyboard over and a click in the surface leads out', async ({ page, context }) => {
  await context.route('https://elsewhere.test/**', (route) => route.fulfill({ contentType: 'text/html', body: 'elsewhere' }))
  await page.goto('/apps/easel')
  const inside = drawing(page)
  const body = inside.getByRole('textbox', { name: 'Body' })
  await expect(inside.getByRole('heading', { name: 'Editing A letter' })).toBeVisible()

  await page.getByRole('button', { name: 'Back to the drawing' }).click()
  await expect(body).toBeFocused()
  await page.keyboard.type('without a click')
  await expect(body).toHaveText('without a click')

  const [popup] = await Promise.all([context.waitForEvent('page'), inside.getByRole('button', { name: 'Link' }).click()])
  await popup.waitForLoadState()
  expect(popup.url()).toBe('https://elsewhere.test/left')
  expect(await popup.evaluate(() => [window.opener === null, document.referrer])).toEqual([true, ''])
  await popup.close()

  const [download] = await Promise.all([page.waitForEvent('download'), inside.getByRole('button', { name: 'Save' }).click()])
  expect(await text(download)).toBe('a sample letter')

  const [made] = await Promise.all([page.waitForEvent('download'), inside.getByRole('button', { name: 'Export' }).click()])
  expect([made.suggestedFilename(), await text(made)]).toEqual(['export.txt', 'without a click'])

  await page.waitForTimeout(6000)
  await page.getByRole('button', { name: 'Tempt the drawing' }).click()
  await expect(page.getByText(/^refused "only right after/)).toBeVisible()
  await expect(page.getByText('held "nothing"')).toBeVisible()
  expect(context.pages()).toHaveLength(1)
})

for (const size of [{ width: 1440, height: 900 }, { width: 375, height: 740 }]) {
  test(`a page that is one surface fills the window at ${size.width}`, async ({ page }, info) => {
    await page.setViewportSize(size)
    await page.goto('/apps/easel/whole')
    const inside = drawing(page)
    await expect(inside.getByRole('textbox', { name: 'Body' })).toBeFocused()
    const title = page.getByRole('heading', { level: 1, name: 'Whole drawing' })
    await expect(page.getByText('Whole drawing')).toHaveCount(1)
    expect(await title.boundingBox()).toMatchObject({ width: 1, height: 1 })
    const frame = await page.locator('iframe[title="Drawing"]').boundingBox()
    const below = await page.evaluate(() => {
      const bar = [...document.querySelectorAll('nav')].map((one) => one.getBoundingClientRect()).find((box) => box.height > 0 && box.width === innerWidth && box.bottom === innerHeight)
      return bar ? bar.top : innerHeight
    })
    expect(Math.round((frame?.y ?? 0) + (frame?.height ?? 0))).toBe(Math.round(below))
    expect(frame?.width).toBeGreaterThan(size.width - 300)
    expect(await page.evaluate(() => document.scrollingElement?.scrollHeight)).toBe(size.height)
    const tall = async () => (await page.locator('iframe[title="Drawing"]').boundingBox())?.height ?? 0
    const before = await tall()
    await page.setViewportSize({ width: size.width, height: size.height + 200 })
    await expect.poll(tall).toBe(before + 200)
    await page.setViewportSize(size)
    await page.screenshot({ path: `test-results/surface-whole-${size.width}-${info.project.name}.png` })
    await page.emulateMedia({ colorScheme: 'dark' })
    await expect.poll(() => inside.locator('html').evaluate((root) => root.classList.contains('dark'))).toBe(true)
    await page.screenshot({ path: `test-results/surface-whole-${size.width}-dark-${info.project.name}.png` })
  })
}
