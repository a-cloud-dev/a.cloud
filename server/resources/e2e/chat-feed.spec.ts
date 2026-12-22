import { expect, test, type Locator, type Page, type Request, type Route } from '@playwright/test'
import { unique } from './helpers'
import { joinAs, makeRoom, openRoom, say } from './support/chatRoom'
import { fillRoom } from './support/longRoom'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

const feedOf = (page: Page): Locator => page.getByRole('log')
const fieldOf = (page: Page): Locator => page.getByRole('textbox', { name: 'Message', exact: true })
const fromEnd = (feed: Locator): Promise<number> => feed.evaluate((element) => Math.round(element.scrollHeight - element.clientHeight - element.scrollTop))
const isRefresh = (request: Request): boolean => request.method() === 'GET' && request.headers()['x-inertia-partial-data'] === 'chat' && !request.url().includes('window=')
const hasWindow = (url: URL): boolean => url.searchParams.get('window') === '240'
const topOf = async (row: Locator): Promise<number> => (await row.boundingBox())?.y ?? Number.NaN

test('a room with a thousand messages draws only those in view and opens at the newest', async ({ page }) => {
  const room = await makeRoom(page, unique('Long'))
  fillRoom(room, 1000)
  await openRoom(page, room, '?window=1000')
  await expect(page.getByText(/^Message 1000/)).toBeInViewport()
  expect(await page.locator('[data-message]').count()).toBeLessThan(60)
  await feedOf(page).focus()
  await page.keyboard.press('Home')
  await expect(page.getByText(/^Message 1( |$)/)).toBeInViewport()
  await page.keyboard.press('End')
  await expect(page.getByText(/^Message 1000/)).toBeInViewport()
  expect(await fromEnd(feedOf(page))).toBeLessThan(3)
})

test('the feed follows new messages at the end and stays put while reading older ones', async ({ page }) => {
  const room = await makeRoom(page, unique('Follow'))
  fillRoom(room, 60)
  await openRoom(page, room)
  const feed = feedOf(page)
  await expect(page.getByText(/^Message 60/)).toBeInViewport()
  await say(page, room, 'Fresh news')
  await expect(feed.getByText('Fresh news')).toBeInViewport()
  await fieldOf(page).fill('one\ntwo\nthree\nfour\nfive')
  await expect(feed.getByText('Fresh news')).toBeInViewport()
  await fieldOf(page).fill('')
  await feed.hover()
  await page.mouse.wheel(0, -900)
  await page.waitForTimeout(300)
  const row = page.locator('[data-message]').nth(8)
  const id = await row.getAttribute('data-message')
  const pinned = page.locator(`[data-message="${id}"]`)
  const before = await topOf(pinned)
  const update = page.waitForResponse((response) => response.request().headers()['x-inertia-partial-data'] === 'chat')
  await say(page, room, 'Later news')
  await update
  await page.waitForTimeout(300)
  expect(Math.abs((await topOf(pinned)) - before)).toBeLessThan(3)
  await expect(feed.getByText('Later news')).not.toBeInViewport()
})

test('scrolling to the start loads earlier messages without moving the ones on screen', async ({ page }) => {
  const room = await makeRoom(page, unique('Earlier'))
  fillRoom(room, 300)
  await openRoom(page, room)
  await expect(page.getByText(/^Message 300/)).toBeInViewport()
  let answer = (): void => undefined
  const wait = new Promise<void>((resolve) => (answer = resolve))
  await page.route('**/*window=240*', async (route) => {
    await wait
    await route.continue()
  })
  await feedOf(page).focus()
  await page.keyboard.press('Home')
  const row = page.getByText(/^Message 225/)
  await expect(row).toBeInViewport()
  await expect(page.getByRole('button', { name: 'Loading' })).toBeVisible()
  const before = await topOf(row)
  answer()
  await expect(page.getByText(/^Message 220/)).toBeAttached()
  await page.waitForTimeout(500)
  expect(Math.abs((await topOf(row)) - before)).toBeLessThan(3)
  await feedOf(page).focus()
  await page.keyboard.press('PageUp')
  await expect(page.getByText(/^Message 21[0-5]/).first()).toBeInViewport()
})

async function answerLate(route: Route, until: Promise<unknown>): Promise<void> {
  const response = await route.fetch()
  await until
  await route.fulfill({ response }).catch(() => undefined)
}

async function expectEarlierStay(page: Page, room: string): Promise<void> {
  await expect(page.getByText(/^Message 220/)).toBeAttached()
  await page.waitForTimeout(1500)
  await expect(page.getByText(/^Message 220/)).toBeAttached()
  await expect(page).toHaveURL(hasWindow)
  await say(page, room, 'Still live')
  await feedOf(page).focus()
  await expect(async () => {
    await page.keyboard.press('End')
    await expect(feedOf(page).getByText('Still live')).toBeInViewport({ timeout: 1000 })
  }).toPass()
  await page.keyboard.press('Home')
  await expect(page.getByText(/^Message (6[1-9]|7\d)( |$)/).first()).toBeInViewport()
}

test('earlier messages stay when the opening refresh is still running while they load', async ({ page }) => {
  const room = await makeRoom(page, unique('Refresh first'))
  fillRoom(room, 300)
  const loaded = page.waitForResponse((response) => hasWindow(new URL(response.url())))
  await page.route('**/chat/*', (route) => (isRefresh(route.request()) ? answerLate(route, loaded.then(() => page.waitForTimeout(500))) : route.fallback()))
  const refresh = page.waitForRequest(isRefresh)
  await openRoom(page, room)
  await refresh
  await feedOf(page).focus()
  await page.keyboard.press('Home')
  await expectEarlierStay(page, room)
})

test('earlier messages stay when the opening refresh is due while they load', async ({ page }) => {
  const room = await makeRoom(page, unique('Refresh second'))
  fillRoom(room, 300)
  const asked = page.waitForRequest((request) => hasWindow(new URL(request.url())))
  const loaded = page.waitForResponse((response) => hasWindow(new URL(response.url())))
  await page.route('**/chat/events', async (route) => {
    await asked
    await route.continue()
  })
  await page.route(hasWindow, (route) => answerLate(route, page.waitForTimeout(1000)), { times: 1 })
  await page.route('**/chat/*', (route) => (isRefresh(route.request()) ? answerLate(route, loaded.then(() => page.waitForTimeout(500))) : route.fallback()))
  await openRoom(page, room)
  await feedOf(page).focus()
  await page.keyboard.press('Home')
  await expectEarlierStay(page, room)
})

test('earlier messages stay when a read marker is answered after they loaded', async ({ page, browser }) => {
  const { guest, username, join } = await joinAs(browser, page, 'Rea')
  const room = await makeRoom(page, unique('Late read'), [username])
  await join(room)
  fillRoom(room, 300)
  await say(guest, room, 'Unread news')
  const loaded = page.waitForResponse((response) => hasWindow(new URL(response.url())))
  const read = page.waitForRequest((request) => request.url().endsWith('/read'))
  await page.route('**/read', async (route) => {
    await loaded
    await page.waitForTimeout(500)
    await route.continue()
  })
  await openRoom(page, room)
  await read
  await feedOf(page).focus()
  await page.keyboard.press('Home')
  await expectEarlierStay(page, room)
  await expect(page.getByRole('navigation').getByText('1', { exact: true })).toHaveCount(0)
  await guest.context().close()
})

test('the first unread message is marked, can be jumped to, and counts as read once seen', async ({ page, browser }) => {
  const { guest, username, join } = await joinAs(browser, page, 'Bea')
  const room = await makeRoom(page, unique('Unread'), [username])
  await join(room)
  await say(guest, room, 'Where I stopped')
  const read = page.waitForRequest((request) => request.url().endsWith('/read'))
  await openRoom(page, room)
  await read
  await page.goto('/chat')
  for (let index = 1; index <= 20; index += 1) await say(guest, room, `News ${index}\nwith a second line\nand a third`)
  const again = page.waitForRequest((request) => request.url().endsWith('/read'))
  await openRoom(page, room)
  await expect(feedOf(page).getByText(/^News 20/)).toBeInViewport()
  await again
  const jump = page.getByRole('button', { name: 'Jump to first unread' })
  await jump.click()
  await expect(page.getByRole('separator', { name: 'New messages' })).toBeInViewport()
  await expect(jump).toBeHidden()
  await page.goto('/chat')
  await openRoom(page, room)
  await expect(feedOf(page).getByText(/^News 20/)).toBeInViewport()
  await expect(jump).toHaveCount(0)
  await guest.context().close()
})

test('a search hit is scrolled into view', async ({ page }) => {
  const room = await makeRoom(page, unique('Search'))
  await say(page, room, 'The blue giraffe')
  fillRoom(room, 70)
  await openRoom(page, room)
  await expect(page.getByText(/^Message 70/)).toBeInViewport()
  await expect(feedOf(page).getByText('The blue giraffe')).toHaveCount(0)
  await page.getByRole('button', { name: 'Search in room' }).click()
  const term = page.getByPlaceholder('Search messages')
  const hit = page.locator('[data-hit]').first()
  await expect(async () => {
    await term.fill('giraffe ')
    await term.press('Enter')
    await expect(hit).toBeVisible({ timeout: 3000 })
  }).toPass({ timeout: 60_000 })
  await hit.click()
  await expect(feedOf(page).getByText('The blue giraffe')).toBeInViewport()
})
