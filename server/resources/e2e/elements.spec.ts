import { mkdirSync } from 'node:fs'
import { resolve } from 'node:path'
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { box, DRAWN, open, SHOTS } from './support/elements'
import { GALLERY as BASE } from './support/gallery'

const WIDTHS = [375, 1440]
const THEMES = ['light', 'dark']
const REACH = 11
const ONE_LINE = 2
const NEAR = 16
const ROW_EDGE = 4

test.use({ baseURL: BASE })

test.beforeAll(() => {
  mkdirSync(SHOTS, { recursive: true })
})

const rowsOf = (page: Page, label: string) => page.getByRole('list', { name: label }).locator('[data-slot="item"]')

const heights = (rows: Locator) => rows.evaluateAll((found) => found.map((row) => row.clientHeight))

const reaches = (target: Locator) =>
  target.evaluate((element, reach) => {
    const { x, y, width, height } = element.getBoundingClientRect()
    return [-reach, reach].every((step) => {
      const found = document.elementFromPoint(x + width / 2, y + height / 2 + step)
      return found !== null && (element === found || element.contains(found))
    })
  }, REACH)

async function faults(page: Page, rules: string[], within = 'body') {
  const results = await new AxeBuilder({ page }).include(within).withRules(rules).analyze()
  return results.violations.flatMap((violation) => violation.nodes.map((node) => `${violation.id}: ${node.html.slice(0, 120)}`))
}

for (const theme of THEMES)
  for (const width of WIDTHS)
    test(`rows at ${width} px, ${theme}`, async ({ page }) => {
      await open(page, 'rows', width, theme)
      await page.screenshot({ path: resolve(SHOTS, `rows-${width}-${theme}.png`), fullPage: true })
      const backlog = rowsOf(page, 'Backlog')
      expect(new Set(await heights(backlog)).size).toBe(1)
      const oneLine = await heights(rowsOf(page, 'One line'))
      expect(new Set(oneLine).size).toBe(1)
      expect(oneLine[0]).toBeLessThanOrEqual(width < 500 ? 48 : 40)
      for (const mark of await rowsOf(page, 'One line').locator('[data-slot="item-ends"]').all()) expect(await mark.evaluate((ends) => ends.scrollWidth - ends.clientWidth)).toBe(0)
      for (const row of await backlog.all()) {
        const title = await box(row.locator('[data-slot="item-title"]'))
        if ((await row.locator('[data-slot="item-ends"]').count()) === 0) continue
        const marks = await box(row.locator('[data-ends] > * > :visible').first())
        if (width < 500) {
          expect(marks.y).toBeGreaterThanOrEqual(title.y + title.height - 1)
          expect(Math.abs(marks.x - title.x)).toBeLessThanOrEqual(1)
          expect(marks.x).toBeLessThan(width)
        } else {
          expect(Math.abs(marks.y + marks.height / 2 - (title.y + title.height / 2))).toBeLessThanOrEqual(4)
        }
      }
      await expect(page.getByText('harbour').first()).toBeVisible({ visible: width > 500 })
    })

test('a button that found no room beside its text keeps its distance to both edges of the line below', async ({ page }) => {
  await open(page, 'kept', 375)
  const [row, button, title] = await Promise.all([rowsOf(page, 'Plans'), page.getByRole('button', { name: /^Restore it/ }), page.getByText('Mooring plan')].map(box))
  expect(button.y).toBeGreaterThan(title.y + title.height)
  expect(row.y + row.height - button.y - button.height).toBeGreaterThanOrEqual(ROW_EDGE)
})

for (const width of WIDTHS)
  test(`every fact of a section is on screen at ${width} px`, async ({ page }) => {
    await open(page, 'facts', width)
    for (const fact of ['mira@example.org', '+43 660 0000000', 'Harbour master', 'Northern office']) {
      const shown = await box(page.getByText(fact))
      expect(shown.x + shown.width).toBeLessThanOrEqual(width)
    }
  })

const RULES: Record<string, string[]> = {
  tabs: ['aria-valid-attr-value'],
  timeline: ['aria-required-children'],
  table: ['empty-table-header', 'aria-required-children'],
  calendar: ['label-content-name-mismatch', 'target-size'],
  beside: ['color-contrast', 'aria-required-children'],
  year: ['label-content-name-mismatch', 'target-size', 'color-contrast'],
  rows: ['target-size', 'color-contrast'],
  hidden: ['list', 'listitem', 'color-contrast'],
  block: ['color-contrast'],
}

for (const [name, rules] of Object.entries(RULES))
  for (const theme of THEMES)
    test(`${name} has no findings, ${theme}`, async ({ page }) => {
      await open(page, name, 1440, theme)
      await page.screenshot({ path: resolve(SHOTS, `${name}-${theme}.png`) })
      expect(await faults(page, rules)).toEqual([])
    })

for (const clock of ['week', 'week-24'])
  for (const width of WIDTHS)
    test(`an entry is spoken with the words and the time it shows: ${clock} at ${width}`, async ({ page }) => {
      await open(page, clock, width)
      const entries = page.locator('[data-occ]')
      await expect.poll(async () => (await entries.allInnerTexts()).join(' ')).toContain(clock === 'week' ? '9:00 AM' : '09:00')
      expect(await faults(page, ['label-content-name-mismatch'])).toEqual([])
    })

test('a row whose marks are all hidden has one line, and what belongs to it stands below', async ({ page }) => {
  await open(page, 'hidden', 375)
  const rows = rowsOf(page, 'Pages')
  const [first, second] = [await box(rows.nth(0)), await box(rows.nth(1))]
  expect(second.height).toBeLessThanOrEqual(49)
  const question = await box(rows.nth(0).getByText('Delete Pier for good?'))
  expect(question.y).toBeGreaterThan(first.y + second.height - 2)
  expect((await box(rows.nth(0).locator('[data-slot=item-title]'))).width).toBeGreaterThan(20)
  await page.screenshot({ path: resolve(SHOTS, 'hidden-375.png') })
  await open(page, 'hidden', 1440)
  expect((await box(rows.nth(0).locator('[data-slot=item-title]'))).width).toBeGreaterThan(20)
  expect((await box(rows.nth(0).getByText('harbour'))).y).toBeLessThan((await box(rows.nth(0).getByText('Delete Pier for good?'))).y)
  await expect(rows.nth(1).getByText('harbour')).toBeVisible()
  await page.screenshot({ path: resolve(SHOTS, 'hidden-1440.png') })
})

test('a day of a month is spoken with the words that are shown', async ({ page }) => {
  await open(page, 'calendar', 1440)
  const days = await page.locator('[role=gridcell] button').evaluateAll((found) => found.map((day) => [day.textContent ?? '', day.getAttribute('aria-label') ?? '']))
  expect(days.filter(([shown = '', spoken = '']) => !spoken.includes(shown))).toEqual([])
})

test('select boxes and calendar bars can be hit across 24 px', async ({ page }) => {
  for (const width of WIDTHS) {
    await open(page, 'rows', width)
    expect(await reaches(page.getByRole('checkbox').first())).toBe(true)
  }
  await open(page, 'table', 1440)
  expect(await reaches(page.getByRole('checkbox').first())).toBe(true)
  await open(page, 'calendar', 1440)
  for (const title of ['Dry dock', 'Inspection', 'Call']) expect(await reaches(page.locator(`[data-occ][title^="${title}"]`))).toBe(true)
})

async function coveredPoints(page: Page) {
  return page.locator('[data-slot="notice"]').evaluate((card) => {
    const { x, y, width, height } = card.getBoundingClientRect()
    const steps = [0.05, 0.25, 0.5, 0.75, 0.95]
    return steps.flatMap((across) => steps.map((down) => document.elementFromPoint(x + width * across, y + height * down))).filter((found) => !card.contains(found)).length
  })
}

async function uncovered(page: Page) {
  for (const width of WIDTHS)
    for (const name of ['calendar', 'table', 'timeline']) {
      await page.setViewportSize({ width, height: 900 })
      await page.goto(`${BASE}/elements.html?case=called-${name}`)
      await expect(page.locator(DRAWN[name] ?? 'main').first()).toBeVisible()
      expect(await coveredPoints(page), `${name} at ${width} px`).toBe(0)
      await page.screenshot({ path: resolve(SHOTS, `called-${name}-${width}.png`) })
    }
}

for (const width of WIDTHS)
  test(`fields in a row share it and stand on one line, and a text in a form is a field with its label, at ${width}`, async ({ page }) => {
    await open(page, 'form', width)
    await page.screenshot({ path: resolve(SHOTS, `form-${width}.png`), fullPage: true })
    const [start, time] = [await box(page.getByRole('textbox', { name: 'Start' })), await box(page.getByRole('combobox', { name: 'Start time' }))]
    const notes = await box(page.getByRole('group', { name: 'Notes' }))
    expect(time.y).toBeCloseTo(start.y, 0)
    expect(time.x).toBeGreaterThan(start.x + start.width)
    expect(time.x + time.width).toBeLessThanOrEqual(notes.x + notes.width + 1)
    for (const [field, button] of [['Notice', 'Remove'], ['Time zone', 'Own zone']] as const) {
      const [left, right] = [await box(page.locator('[data-slot=field]').filter({ hasText: field })), await box(page.getByRole('button', { name: button }))]
      expect(Math.abs(left.y + left.height - right.y - right.height)).toBeLessThanOrEqual(ONE_LINE)
      expect(right.x + right.width).toBeLessThanOrEqual(notes.x + notes.width + 1)
      expect(right.x - left.x - left.width).toBeLessThanOrEqual(NEAR)
    }
    await page.getByRole('textbox', { name: 'Notes' }).fill('Bring gloves')
    await expect(page.getByText('Add notes')).toHaveCount(0)
    expect(await faults(page, ['label', 'aria-input-field-name', 'button-name', 'color-contrast'])).toEqual([])
  })

test('a card lies above the heads of a page', async ({ page }) => {
  await uncovered(page)
})

const news = (id: number, title: string) => ({ id: `suite-${id}`, app: 'notes', kind: 'shared', title, href: '/home', details: {}, at: id, read: false })

const arrive = (page: Page, items: object[]) => page.evaluate(`window.arrive(${JSON.stringify(items)})`)

for (const width of WIDTHS)
  test(`a new notification shows as a card at ${width} px, in one of two tabs`, async ({ context, page }) => {
    const other = await context.newPage()
    for (const tab of [other, page]) {
      await tab.setViewportSize({ width, height: 700 })
      await tab.goto('/arrivals.html')
      await expect(tab.getByRole('heading', { name: 'Harbour plan' })).toBeVisible()
    }
    const items = [news(1, 'Mira Holt shared "Quay repairs" with you')]
    await arrive(page, items)
    await expect(page.locator('[data-slot="notice"]')).toContainText('Quay repairs')
    await arrive(other, items)
    await arrive(other, [...items, news(2, 'Mira Holt shared "Tide table" with you')])
    await expect(other.locator('[data-slot="notice"]')).toContainText('Tide table')
    await expect(other.locator('[data-slot="notice"]')).not.toContainText('Quay repairs')
    await page.screenshot({ path: resolve(SHOTS, `arrived-${width}.png`) })
  })

test('the narrow side bar shows calendars as ticks, no month, and nothing reaches over its edge', async ({ page }) => {
  await open(page, 'rail', 1024)
  const rail = page.locator('[data-nav="strip"]')
  await expect(rail.getByRole('checkbox')).toHaveCount(3)
  await expect(rail.locator('[data-slot="month-picker"]')).toHaveCount(0)
  await rail.getByRole('checkbox', { name: 'Ferries' }).hover()
  await expect(page.getByRole('tooltip')).toHaveText('Ferries')
  await page.screenshot({ path: `${SHOTS}/rail.png`, clip: { x: 0, y: 0, width: 260, height: 420 } })
  expect(await rail.evaluate((side) => side.scrollWidth - side.clientWidth)).toBe(0)
  const edge = await box(rail)
  for (const button of await rail.getByRole('button').all()) {
    const { x, width } = await box(button)
    expect(x).toBeGreaterThanOrEqual(edge.x)
    expect(x + width).toBeLessThanOrEqual(edge.x + edge.width)
  }
  await rail.getByRole('button', { name: 'More for Ferries' }).click()
  await expect(page.getByRole('menuitem', { name: 'Share' })).toBeVisible()
})

async function movedWhileLoading(page: Page, name: string, width: number, part: RegExp, loaded: string) {
  let release = () => {}
  const held = new Promise<void>((resolve) => (release = resolve))
  await page.route(part, async (route) => {
    await held
    await route.continue()
  })
  await page.setViewportSize({ width, height: 900 })
  await page.goto(`/elements.html?case=${name}`, { waitUntil: 'commit' })
  const below = page.getByText('Below')
  await expect(below).toBeVisible()
  await expect.poll(() => below.evaluate((text) => document.fonts.check(getComputedStyle(text).font, text.textContent ?? ''))).toBe(true)
  const before = await box(below)
  await expect(page.locator(loaded)).toHaveCount(0)
  release()
  await expect(page.locator(loaded).first()).toBeVisible()
  return Math.abs((await box(below)).y - before.y)
}

for (const width of WIDTHS)
  test(`a calendar holds its place while it loads, at ${width}`, async ({ page }) => {
    expect(await movedWhileLoading(page, 'week', width, /assets\/calendar-[\w-]{8}\.js/, '[data-occ]')).toBe(0)
  })

for (const name of ['comment', 'description', 'undescribed', 'composer', 'letter'])
  for (const width of WIDTHS)
    test(`formatted text holds its place while it loads: ${name} at ${width}`, async ({ page }) => {
      expect(await movedWhileLoading(page, name, width, /richtext[^/]*\.js/i, '.ProseMirror, button')).toBeLessThanOrEqual(2)
    })

test('the wheel turns the month once for a movement, and only when the page has nothing left to scroll', async ({ page }) => {
  await open(page, 'calendar', 1440)
  const shown = (name: string) => expect(page.getByRole('grid', { name })).toBeVisible()
  await page.locator('[data-occ]').first().hover()
  for (const _ of [1, 2, 3, 4]) await page.mouse.wheel(0, 60)
  await shown('February 2027')

  await open(page, 'calendar', 1440)
  await page.setViewportSize({ width: 1440, height: 300 })
  await page.mouse.move(700, 150)
  await page.mouse.wheel(0, 120)
  await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(0)
  await shown('January 2027')
})

for (const theme of THEMES)
  for (const width of WIDTHS)
    test(`an action with a text stands in its row at ${width} px, ${theme}`, async ({ page }) => {
      await open(page, 'kept', width, theme)
      await page.screenshot({ path: resolve(SHOTS, `kept-${width}-${theme}.png`), fullPage: true })
      for (const row of await rowsOf(page, 'Trash').all()) {
        const button = row.getByText('Restore', { exact: true })
        await expect(button).toBeVisible()
        const { x, width: wide } = await box(button)
        expect(x + wide).toBeLessThanOrEqual(width)
        await expect(row.getByRole('button', { name: /^Actions of/ })).toBeVisible()
      }
      await expect(page.getByRole('status', { name: 'More' })).toBeVisible()
      expect(await faults(page, ['color-contrast', 'button-name', 'label-content-name-mismatch'])).toEqual([])
    })
