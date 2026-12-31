import { expect, test, type Request } from '@playwright/test'
import { painted, timePasses } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'

const GAPS_MS = [0, 10, 20, 40]
const SLOW_MS = 400
const PHONE = { width: 390, height: 780 }

test.beforeEach(async ({ page }) => {
  await enter(page)
})

for (const slow of ['Jonas', 'Mira'])
  test(`of two conversations pressed at once the last one opens, with ${slow} answering late`, async ({ page }) => {
    await page.route(`**/apps/showcase/talk/${slow}`, async (route) => {
      await new Promise((resolve) => setTimeout(resolve, SLOW_MS))
      await route.continue().catch(() => undefined)
    })
    const open = new Set<Request>()
    page.on('request', (request) => void (request.url().includes('/talk/') && open.add(request)))
    page.on('requestfinished', (request) => void open.delete(request))
    page.on('requestfailed', (request) => void open.delete(request))
    await page.clock.install()
    for (const gap of GAPS_MS) {
      await page.goto('/apps/showcase/talk/Lea')
      await expect(page.getByText('Open: Lea')).toBeVisible()
      const at = async (name: string) => {
        const box = await page.getByRole('main').getByText(name, { exact: true }).boundingBox()
        if (!box) throw new Error(`${name} is not on screen`)
        return [box.x + box.width / 2, box.y + box.height / 2] as const
      }
      const [first, last] = [await at('Jonas'), await at('Mira')]
      await page.mouse.click(...first)
      await timePasses(page, gap)
      await page.mouse.click(...last)
      await expect(page.getByText('Open: Mira')).toBeVisible()
      await expect.poll(() => open.size).toBe(0)
      await painted(page)
      await expect(page.getByText('Open: Mira'), `${gap} ms apart`).toBeVisible()
      await expect(page).toHaveURL(/\/talk\/Mira$/)
    }
  })

for (const way of ['the arrow', 'the browser'])
  test(`${way} leads from what is open back to the list an app draws itself, on a phone only`, async ({ page }) => {
    await page.goto('/apps/showcase/talk/Lea')
    const arrow = page.getByRole('button', { name: 'Back to Talks' })
    await expect(page.getByText('Open: Lea')).toBeVisible()
    await expect(arrow).toHaveCount(0)
    await page.setViewportSize(PHONE)
    await page.goto('/apps/showcase/talk/none')
    await expect(page.getByText('Open: none')).toBeVisible()
    await expect(arrow).toHaveCount(0)
    await page.getByRole('main').getByText('Jonas', { exact: true }).click()
    await expect(page.getByText('Open: Jonas')).toBeVisible()
    await expect(arrow).toBeVisible()
    if (way === 'the arrow') await arrow.click()
    else await page.goBack()
    await expect(page.getByText('Open: none')).toBeVisible()
    await expect(page).toHaveURL(/\/talk\/none$/)
    await expect(arrow).toHaveCount(0)
  })

test('a call shows above an open window of an app on a phone and can be answered', async ({ page }, info) => {
  await page.setViewportSize(PHONE)
  await page.goto('/apps/showcase/talk/Lea')
  await page.getByRole('button', { name: 'Wait for a call' }).click()
  await page.getByRole('button', { name: 'Write' }).click()
  await expect(page.getByRole('dialog', { name: 'New letter' })).toBeVisible()
  const card = page.locator('[data-slot="notice"]')
  await expect(card).toContainText('is calling')
  await page.screenshot({ path: `test-results/call-above-window-${info.project.name}.png` })
  await card.getByRole('button', { name: 'Answer' }).click()
  await expect(card).toHaveCount(0)
  await expect(page.getByRole('dialog', { name: 'New letter' })).toBeVisible()
})
