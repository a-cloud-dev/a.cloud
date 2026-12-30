import { expect, test, type Locator, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const start = async (page: Page, address: string, width: number, title: string) => {
  await page.setViewportSize({ width, height: 740 })
  await enter(page)
  await page.goto(`/apps/easel/${address}`)
  await expect(page.getByRole('heading', { name: title, exact: true }).first()).toBeAttached()
}

const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (!box) throw new Error('it has no box')
  return box
}

const middle = async (part: Locator) => {
  const { y, height } = await boxOf(part)
  return y + height / 2
}

for (const width of [1200, 375])
  test(`a row of actions stays at the top while a long letter scrolls, on ${width} pixels`, async ({ page }) => {
    await start(page, 'long-letter', width, 'A long letter')
    const first = page.getByRole('button', { name: 'Do archive' })
    await page.getByRole('button', { name: 'Answer' }).scrollIntoViewIfNeeded()
    for (const name of ['Do archive', 'Do trash', 'Do bell']) await expect(page.getByRole('button', { name })).toBeInViewport()
    expect((await boxOf(first)).y).toBeLessThan(110)
    await first.click()
    await expect(page.getByText('Done: archive')).toBeAttached()
    const main = page.locator('[data-slot="page-body"]')
    await main.getByRole('button', { name: 'More', exact: true }).click()
    await page.getByRole('menuitem', { name: 'Print' }).click()
    await expect(page.getByText('Done: print')).toBeAttached()
  })

for (const width of [1200, 1000, 375])
  test(`nothing of the letter is seen above the row that stays, on ${width} pixels`, async ({ page }) => {
    await start(page, 'long-letter', width, 'A long letter')
    const row = page.locator('[data-slot="row"]', { has: page.getByRole('button', { name: 'Do archive' }) })
    await page.getByRole('button', { name: 'Answer' }).scrollIntoViewIfNeeded()
    const seen = await row.evaluate((element) => {
      const under = document.querySelector('#main')?.getBoundingClientRect().top ?? 0
      const { left, right, bottom, top } = element.getBoundingClientRect()
      const hits: string[] = []
      for (let y = under + 1; y < bottom; y += 2)
        for (let x = left + 2; x < right; x += 40) {
          const hit = document.elementFromPoint(x, y)
          if (hit?.closest('.ProseMirror')) hits.push(`${x},${y}`)
        }
      return { gap: Math.round(top - under), hits }
    })
    expect(seen).toEqual({ gap: 0, hits: [] })
  })

test('what finds no room in it goes into the one menu with the three dots', async ({ page }) => {
  await start(page, 'long-letter', 300, 'A long letter')
  const main = page.locator('[data-slot="page-body"]')
  await expect(main.getByRole('button', { name: 'Do comment' })).toHaveCount(0)
  await expect(main.getByRole('button', { name: 'More', exact: true })).toHaveCount(1)
  await main.getByRole('button', { name: 'More', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Do comment' }).click()
  await expect(page.getByText('Done: comment')).toBeAttached()
})

for (const width of [1200, 375])
  test(`a text that opens below the edge ready to type comes into view, on ${width} pixels`, async ({ page }) => {
    await start(page, 'long-letter', width, 'A long letter')
    const answer = page.getByRole('button', { name: 'Answer' })
    await answer.scrollIntoViewIfNeeded()
    await answer.click()
    const text = page.getByRole('textbox', { name: 'Your answer' })
    await expect(text).toBeFocused()
    await expect(text).toBeInViewport({ ratio: 0.9 })
    await page.keyboard.type('Yes')
    await expect(text).toHaveText('Yes')
  })

test('it leaves somebody alone who scrolls just then', async ({ page }) => {
  await start(page, 'long-letter', 1200, 'A long letter')
  const answer = page.getByRole('button', { name: 'Answer' })
  await answer.scrollIntoViewIfNeeded()
  await page.evaluate(() => {
    const scroll = () => {
      document.dispatchEvent(new WheelEvent('wheel'))
      requestAnimationFrame(scroll)
    }
    scroll()
  })
  await answer.press('Enter')
  const text = page.getByRole('textbox', { name: 'Your answer' })
  await expect(text).toBeFocused()
  await page.evaluate(async () => {
    for (let drawn = 0; drawn < 4; drawn += 1) await new Promise(requestAnimationFrame)
  })
  await expect(text).not.toBeInViewport({ ratio: 0.9 })
})

test('files are a paper clip beside buttons, their names stand below, and the words behind a field stand on its line', async ({ page }) => {
  await start(page, 'long-letter', 1200, 'A long letter')
  await page.getByRole('button', { name: 'Answer' }).click()
  const clip = page.getByRole('button', { name: 'Choose files' })
  const send = page.getByRole('button', { name: 'Send' })
  expect((await boxOf(clip)).width).toBe(32)
  await expect.poll(async () => (await middle(clip)) - (await middle(send))).toBe(0)
  await page.locator('input[type="file"]').setInputFiles({ name: 'quay.txt', mimeType: 'text/plain', buffer: Buffer.from('quay') })
  await expect(page.getByText('quay.txt').first()).toBeVisible()
  expect((await boxOf(page.getByText('quay.txt').last())).y).toBeGreaterThan((await boxOf(send)).y + 30)
  const to = await middle(page.locator('label', { hasText: 'To' }))
  for (const name of ['Cc', 'Bcc']) expect(Math.abs((await middle(page.getByRole('button', { name, exact: true }))) - to)).toBeLessThanOrEqual(1)
})

for (const [address, width, isBeside] of [['harbour', 1400, true], ['harbour?readable', 1600, true], ['harbour?readable', 1000, false], ['harbour', 375, false]] as const)
  test(`the headings stand ${isBeside ? 'beside' : 'closed above'} the text of ${address} on ${width} pixels and lead to them`, async ({ page }) => {
    await start(page, address, width, 'Harbour')
    const contents = page.getByRole('navigation', { name: 'Contents' })
    if (!isBeside) await contents.getByRole('button', { name: 'Contents' }).click()
    const entries = contents.locator('ol').getByRole('button')
    await expect(entries).toHaveText(['Berths', 'North quay', 'Tides', 'Office'])
    if (isBeside) expect((await boxOf(contents)).x).toBeGreaterThan((await boxOf(page.getByRole('heading', { name: 'Berths' }))).x + 500)
    await expect(entries.nth(0)).toHaveAttribute('aria-current', 'location')
    await entries.nth(2).click()
    await expect(page.getByRole('heading', { name: 'Tides' })).toBeInViewport()
    if (!isBeside) return
    await expect(entries.nth(2)).toHaveAttribute('aria-current', 'location')
    await expect(entries.nth(2)).toBeInViewport()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  })

test('a comment shows its tools over marked text or after a press, and finds people', async ({ page }) => {
  await start(page, 'comments', 1200, 'Comments')
  const field = page.getByRole('textbox', { name: 'Comment' })
  const box = page.getByRole('group', { name: 'Comment' })
  await expect(page.getByRole('toolbar')).toHaveCount(0)
  expect((await boxOf(box)).height).toBeLessThanOrEqual(40)
  await field.click()
  await page.keyboard.type('Ask @le')
  await expect(page.getByRole('option')).toHaveCount(2)
  await page.keyboard.press('Enter')
  await expect(field).toContainText('Lea Berg')
  await page.keyboard.press('ControlOrMeta+a')
  await expect(page.getByRole('button', { name: 'Bold' })).toBeVisible()
  const height = (await boxOf(box)).height
  await page.getByRole('button', { name: 'Bold' }).click()
  await expect(field.locator('strong')).toHaveCount(1)
  expect((await boxOf(box)).height).toBe(height)
  await page.keyboard.press('ArrowRight')
  await page.getByRole('button', { name: 'Formatting', exact: true }).click()
  await expect(box.getByRole('toolbar')).toBeVisible()
  await expect(box.getByRole('button', { name: 'Bold' })).toBeVisible()
})

test('a field for files without a label has no line for one', async ({ page }) => {
  await start(page, 'comments', 1200, 'Comments')
  const choose = page.getByRole('button', { name: 'Choose file' })
  const group = page.getByRole('group', { name: 'Choose file' })
  expect((await boxOf(choose)).y).toBe((await boxOf(group)).y)
})

test('a page has pictures, title, tabs and tools on one line, and on a phone the tabs on their own', async ({ page }) => {
  await start(page, 'crew', 1200, 'Harbour crew')
  const head = page.locator('[data-slot="page-head"]')
  const title = page.getByRole('heading', { name: 'Harbour crew' })
  const tabs = page.getByRole('tablist', { name: 'Views' })
  expect((await boxOf(head)).height).toBeLessThanOrEqual(56)
  expect(Math.abs((await middle(title)) - (await middle(tabs)))).toBeLessThanOrEqual(2)
  expect((await boxOf(tabs)).x - (await boxOf(title)).x).toBeLessThan(300)
  await expect(page.getByRole('banner').getByRole('button', { name: 'Members, 4' })).toBeVisible()
  await page.setViewportSize({ width: 375, height: 740 })
  await expect(page.getByRole('banner').getByText('Harbour crew')).toBeVisible()
  expect((await boxOf(tabs)).x).toBeLessThanOrEqual(16)
  expect((await boxOf(head)).height).toBeLessThanOrEqual(56)
})

test('a comment stands at its height before its part has arrived', async ({ page }) => {
  let arrive = () => {}
  const arrived = new Promise<void>((resolve) => (arrive = resolve))
  await page.route(/\/richtext-[\w-]{8}\.js/, async (route) => {
    await arrived
    await route.continue()
  })
  await start(page, 'comments', 1200, 'Comments')
  const below = page.getByRole('button', { name: 'Choose file' })
  const before = (await boxOf(below)).y
  await expect(page.getByRole('textbox', { name: 'Comment' })).toHaveCount(0)
  arrive()
  await expect(page.getByRole('textbox', { name: 'Comment' })).toBeVisible()
  expect(Math.abs((await boxOf(below)).y - before)).toBeLessThanOrEqual(1)
})

test('the buttons in the foot of a window are 44 pixels for a finger', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 375, height: 740 }, hasTouch: true })
  await start(page, 'write?shape=below', 375, 'Post')
  await page.getByRole('button', { name: 'New letter' }).click()
  const foot = page.getByRole('dialog', { name: 'New letter' }).locator('footer')
  await expect(foot.getByRole('button', { name: 'Attach files' })).toBeVisible()
  await expect(foot.getByRole('button', { name: 'Formatting', exact: true })).toBeVisible()
  for (const button of await foot.getByRole('button').all()) {
    const { width, height } = await boxOf(button)
    expect(Math.min(width, height)).toBeGreaterThanOrEqual(44)
  }
  const last = await boxOf(foot.getByRole('button', { name: 'Discard' }))
  expect(last.x + last.width).toBeLessThanOrEqual(375)
  await page.close()
})
