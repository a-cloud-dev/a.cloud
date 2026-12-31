import { expect, test, type Locator, type Page } from '@playwright/test'
import { enter } from './shell.ts'

const TEXT = ['font-family', 'font-size', 'font-weight', 'line-height', 'color']
const GROUND = ['background-color', 'opacity', 'box-shadow']
const EDGE = ['border-top-width', 'border-top-style', 'border-top-color', 'border-top-left-radius']
const ROOM = ['height', 'padding-left', 'padding-right', 'column-gap', 'cursor']

type Pair = { name: string; theirs: Locator; ours: Locator; looks: string[] }

const inside = (page: Page) => page.frameLocator('iframe[title="Drawing"]')

const look = (one: Locator, looks: string[]) =>
  one.evaluate(async (element, names) => {
    await new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn)))
    const styles = getComputedStyle(element)
    const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true })
    const dot = (colour: string) => {
      if (!canvas) return colour
      canvas.clearRect(0, 0, 1, 1)
      canvas.fillStyle = colour
      canvas.fillRect(0, 0, 1, 1)
      const [red, green, blue, alpha = 0] = canvas.getImageData(0, 0, 1, 1).data
      return alpha === 0 ? 'none' : [red, green, blue, alpha].join(' ')
    }
    const plain = (value: string) => value.replace(/(?:rgba?|color|oklab|oklch)\([^)]*\)/g, dot)
    const edged = Number.parseFloat(styles.borderTopWidth) > 0
    const seen = names.filter((name) => edged || !/^border-top-(style|color)$/.test(name)).map((name) => [name, plain(styles.getPropertyValue(name))])
    return Object.fromEntries(seen.map(([name, value]) => [name, name === 'box-shadow' ? value?.split(', ').filter((part) => !part.startsWith('none')).join(', ') : value]))
  }, looks)

function pairs(page: Page): Pair[] {
  const theirs = inside(page)
  const ours = page.locator('main')
  const buttons = ['Outlined', 'Filled', 'Text', 'Quiet', 'Danger', 'Off', 'Filled off', 'Star', 'Pinned'].map((name) => ({ name, theirs: theirs.getByRole('button', { name, exact: true }), ours: ours.getByRole('button', { name, exact: true }), looks: [...TEXT, ...GROUND, ...EDGE, ...ROOM] }))
  const icons = ['Star', 'Pinned'].map((name) => ({ name: `icon of ${name}`, theirs: theirs.getByRole('button', { name, exact: true }).locator('svg'), ours: ours.getByRole('button', { name, exact: true }).locator('svg'), looks: ['fill', 'stroke', 'stroke-width', 'width', 'height'] }))
  const ticks = ['Checked', 'Empty'].map((name) => ({ name, theirs: theirs.getByRole('checkbox', { name, exact: true }), ours: ours.getByRole('checkbox', { name, exact: true }), looks: [...GROUND, ...EDGE, 'height', 'width'] }))
  const chips = ['Tag', 'Tinted'].map((name) => ({ name, theirs: theirs.getByText(name, { exact: true }), ours: ours.locator('[data-slot="tag"], [data-slot="status-chip"]').filter({ hasText: name }), looks: [...TEXT, ...GROUND, ...EDGE, ...ROOM] }))
  const rows = ['First row', 'Chosen row'].flatMap((name) => {
    const [row, held] = [theirs, ours].map((side) => side.getByRole('button', { name, exact: true }))
    if (!row || !held) return []
    return [{ name, theirs: row, ours: held, looks: [...TEXT, ...ROOM] }, { name: `ground of ${name}`, theirs: row, ours: held.locator('xpath=..'), looks: ['background-color'] }]
  })
  const field = theirs.getByRole('textbox', { name: 'Field' })
  const written = ours.getByRole('textbox', { name: 'Field' })
  return [...buttons, ...icons, ...ticks, ...chips, ...rows, { name: 'Field', theirs: field, ours: written.locator('xpath=..'), looks: [...TEXT, ...GROUND, ...EDGE, 'height'] }, { name: 'words of Field', theirs: field, ours: written, looks: [...TEXT, 'padding-left', 'padding-right', 'cursor'] }]
}

const alike = ({ name, theirs, ours, looks }: Pair, how: string) =>
  expect.soft(async () => expect(await look(theirs, looks)).toEqual(await look(ours, looks)), `${name}, ${how}`).toPass({ timeout: 20_000 })

async function open(page: Page) {
  await enter(page)
  await page.goto('/apps/easel/looks')
  await expect(inside(page).getByRole('button', { name: 'Outlined' })).toBeVisible()
}

for (const theme of ['light', 'dark'] as const)
  test(`a surface draws its parts as the page does, ${theme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
    await open(page)
    for (const pair of pairs(page)) await alike(pair, 'at rest')
  })

async function alikeWhile({ name, theirs, ours, looks }: Pair, how: string, act: (one: Locator) => Promise<void>) {
  await act(ours)
  const wanted = await look(ours, looks)
  await act(theirs)
  await expect.soft(async () => expect(await look(theirs, looks)).toEqual(wanted), `${name}, ${how}`).toPass({ timeout: 20_000 })
  return wanted
}

test('under the pointer and with the keyboard they look the same too', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await open(page)
  const all = pairs(page)
  const named = (...names: string[]) => all.filter(({ name }) => names.includes(name))
  for (const pair of named('Outlined', 'Filled', 'Text', 'Quiet', 'Danger', 'Star', 'Pinned', 'Empty', 'ground of First row', 'ground of Chosen row')) await alikeWhile(pair, 'under the pointer', (one) => one.hover())

  await page.mouse.move(0, 0)
  const shadows = []
  for (const pair of named('Outlined', 'Filled', 'Text', 'Danger', 'Star', 'Checked', 'First row')) {
    const seen = await alikeWhile({ ...pair, looks: [...pair.looks, 'outline-style', 'box-shadow'] }, 'focused', (one) => one.press('Shift'))
    shadows.push(seen['box-shadow'])
  }
  expect(shadows).not.toContain('')
  for (const pair of named('Field')) await alikeWhile(pair, 'focused', (one) => one.locator('input').or(one).last().press('Shift'))
})

for (const theme of ['light', 'dark'] as const)
  test(`the bar for chosen things is the same in a surface and on a page, ${theme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
    await enter(page)
    await page.goto('/apps/easel/both')
    const [theirs, ours] = [inside(page), page.locator('main')].map((side) => side.getByRole('toolbar', { name: 'Actions for the selection' }))
    if (!theirs || !ours) return
    await expect(theirs).toBeVisible()
    await alike({ name: 'the bar', theirs, ours, looks: [...GROUND, ...EDGE, 'height', 'width', 'padding-left', 'padding-right', 'column-gap'] }, 'at rest')
    await alike({ name: 'the number', theirs: theirs.getByRole('status'), ours: ours.getByRole('status'), looks: [...TEXT, 'margin-right', 'width'] }, 'at rest')
    const names = ['Clear selection', 'Select all 40', 'Archive', 'Star', 'Label', 'Merge', 'Report spam', 'More actions']
    const placeOf = (bar: Locator, name: string) => bar.evaluate((one, label) => {
      const button = [...one.querySelectorAll('button')].find((own) => (own.getAttribute('aria-label') ?? own.textContent) === label)
      return Math.round((button?.getBoundingClientRect().left ?? -1) - one.getBoundingClientRect().left)
    }, name)
    for (const name of names) {
      const [mine, own] = [theirs, ours].map((side) => side.getByRole('button', { name, exact: true }))
      if (mine && own) await alike({ name, theirs: mine, ours: own, looks: [...TEXT, ...GROUND, ...EDGE, ...ROOM, 'width'] }, 'at rest')
      expect.soft(await placeOf(theirs, name), name).toBe(await placeOf(ours, name))
    }
  })
