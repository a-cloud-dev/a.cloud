import { expect, test, type Page } from '@playwright/test'
import { enter, requestLog } from './shell.ts'

const KEY = 'tide-4711'
const secret = (page: Page) => page.getByRole('textbox', { name: 'Key of the gate' }).or(page.getByLabel('Key of the gate'))

test.beforeEach(async ({ page }) => {
  await enter(page)
  await page.goto('/apps/easel/quays')
  await expect(page.getByRole('button', { name: 'Show the lighthouse' })).toBeVisible()
})

test('an app brings a part of its page into sight', async ({ page }) => {
  const light = page.getByRole('region', { name: 'Lighthouse' })
  await expect(light).not.toBeInViewport()
  await page.getByRole('button', { name: 'Show the lighthouse' }).click()
  await expect(light).toBeInViewport({ ratio: 1 })
})

test('a visit that asks goes at once, and once something is written it waits for the person', async ({ page }) => {
  await secret(page).fill(KEY)
  await page.getByRole('button', { name: 'To the labels' }).click()
  const asking = page.getByRole('dialog')
  await asking.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByText('Told: stayed')).toBeVisible()
  await expect(page).toHaveURL('/apps/easel/quays')

  await page.getByRole('button', { name: 'To the labels' }).click()
  await asking.getByRole('button', { name: 'Leave' }).click()
  await expect(page).toHaveURL('/apps/easel/labels')

  await page.goto('/apps/easel/quays')
  await page.getByRole('button', { name: 'To the labels' }).click()
  await expect(page).toHaveURL('/apps/easel/labels')
})

test('a file that takes twelve seconds is announced and then saved, one for a press', async ({ page }) => {
  await page.route('**/apps/easel/quays', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 12_000))
    await route.continue()
  })
  const saved = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Save the plan' }).click()
  const notice = page.getByText('Your file is being made.')
  await expect(notice).toBeVisible()
  expect((await saved).suggestedFilename()).toBe('plan.txt')
  await expect(notice).toHaveCount(0)
  await expect(page.getByText('Told: plan saved')).toBeVisible()
})

test('a surface gets small pictures of the files it may read, in two sizes of the cloud', async ({ page }) => {
  await expect(page.frameLocator('iframe[title="Pictures"]').getByText('plan 96x48, plan 400x200, notes none, other refused')).toBeVisible()
  const asked = (await requestLog(page)).filter((line) => line.includes('/thumbnail'))
  expect(new Set(asked)).toEqual(new Set(['GET /files/12/thumbnail?size=256&v=plan-1', 'GET /files/12/thumbnail?size=1024&v=plan-1']))
})

test('a secret is hidden, shown when asked, and left nowhere in the browser', async ({ page }) => {
  await secret(page).fill(KEY)
  await expect(secret(page)).toHaveAttribute('type', 'password')
  await expect(secret(page)).toHaveAttribute('autocomplete', 'new-password')
  await page.getByRole('button', { name: 'Show', exact: true }).click()
  await expect(secret(page)).toHaveAttribute('type', 'text')
  expect(await page.evaluate(() => JSON.stringify([{ ...localStorage }, { ...sessionStorage }, history.state]))).not.toContain(KEY)
})

test('a task is renamed where it stands and moved out and in with the keys', async ({ page }) => {
  const title = (name: string) => page.getByRole('list', { name: 'Tasks' }).getByRole('button', { name, exact: true })
  const left = async () => (await title('Order the chain').boundingBox())?.x ?? 0
  await title('Order the rope').click()
  await page.getByRole('textbox', { name: 'Order the rope' }).fill('Order the chain')
  await page.keyboard.press('Enter')
  await expect(title('Order the chain')).toBeFocused()
  const before = await left()
  await page.keyboard.press('Shift+ArrowLeft')
  await expect.poll(left).toBe(before - 28)
  await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(left).toBe(before)
  await expect(title('Order the chain')).toBeFocused()
})
