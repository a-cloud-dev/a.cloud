import { chromium, expect, test, type Page } from '@playwright/test'
import { painted } from '../e2e/support/moments.ts'
import { enter } from './shell.ts'
import { clear, EMPTY, get, heldIn, keys, openVault, put, signInAnew, signInAs, signOut, steer } from './vault.ts'

const traces = async (page: Page) => (await page.context().cookies()).filter(({ name }) => name.startsWith('acloud_kept_')).map(({ name }) => name)

test.beforeEach(async ({ page }) => enter(page))

const watchSignIn = (page: Page) =>
  page.addInitScript(() => {
    if (location.pathname !== '/login') return
    const seen = new MutationObserver(() => {
      if (!document.querySelector('input[type="password"]')) return
      seen.disconnect()
      const request = indexedDB.open('acloud-device')
      request.onsuccess = () => {
        const count = request.result.transaction('stores').objectStore('stores').count()
        count.onsuccess = () => sessionStorage.setItem('held', String(count.result))
      }
    })
    seen.observe(document, { childList: true, subtree: true })
  })

test('a sign-out empties every store of the person before the sign-in page is shown, also for another tab', async ({ page, context }) => {
  await put(await openVault(page, '/apps/cabinet'), { b: [2] })
  await put(await openVault(page), { a: [1] })
  const beside = await context.newPage()
  const other = await openVault(beside)
  expect(await get(other, ['a'])).toEqual({ value: [[1]] })
  expect(await traces(page)).toHaveLength(2)
  await watchSignIn(page)

  await signOut(page)
  await expect(page).toHaveURL(/\/login$/)
  await expect(page.getByLabel('Username or email')).toBeVisible()

  await expect.poll(() => page.evaluate(() => sessionStorage.getItem('held'))).toBe('0')
  expect(await heldIn(page)).toEqual(EMPTY)
  expect(await traces(page)).toEqual([])
  expect(await get(other, ['a'])).toEqual({ code: 'ended' })
  expect(await put(other, { a: [9] })).toEqual({ code: 'ended' })
  expect(await heldIn(page)).toEqual(EMPTY)

  await signInAs(page, 'anna')
  expect(await keys(await openVault(page))).toEqual({ value: [] })
  expect(await get(other, ['a'])).toEqual({ code: 'ended' })
})

test('a sign-out does not wait for a tab that hangs in the middle of a change', async ({ page, context }) => {
  await put(await openVault(page), { a: [1] })
  const beside = await context.newPage()
  const other = await openVault(beside)
  await other.evaluate(`void window.surface.store.change({ put: Object.fromEntries(Array.from({ length: 60 }, (_, at) => ['big' + at, new Uint8Array(100000)])) }); 0`)
  void beside.evaluate(() => {
    for (;;) performance.now()
  }).catch(() => undefined)

  const asked = page.waitForRequest(/\/logout$/)
  await signOut(page)
  await asked
  await expect(page.getByLabel('Username or email')).toBeVisible({ timeout: 15000 })
  await beside.close()
  await expect.poll(() => heldIn(page), { timeout: 15000 }).toEqual(EMPTY)
})

test('a sign-in page empties what a tab that broke down at its sign-out has left', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await page.evaluate(() => {
    const token = /XSRF-TOKEN=([^;]+)/.exec(document.cookie)?.[1] ?? ''
    return fetch('/logout', { method: 'POST', headers: { 'X-XSRF-TOKEN': decodeURIComponent(token) }, redirect: 'manual' })
  })
  expect((await heldIn(page)).stores).toBe(1)
  await watchSignIn(page)
  await page.goto('/login')
  await expect.poll(() => page.evaluate(() => sessionStorage.getItem('held'))).toBe('0')
  expect(await heldIn(page)).toEqual(EMPTY)
})

test('a session that ran out keeps the store for the same person', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await steer(page, 'session=ranOut')
  await signInAs(page, 'anna')
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })
})

test('another person never reaches a store that was kept, and an old tab ends when they come', async ({ page, context }) => {
  const beside = await context.newPage()
  const old = await openVault(beside)
  await put(old, { a: [1] })
  await steer(page, 'session=ranOut')
  await signInAs(page, 'ben')

  const bens = await openVault(page)
  expect(await keys(bens)).toEqual({ value: [] })
  expect(await get(bens, ['a'])).toEqual({ value: [null] })
  expect(await put(bens, { a: [2] })).toEqual({ value: 'kept' })
  expect(await get(old, ['a'])).toEqual({ code: 'ended' })
  expect(await put(old, { a: [3] })).toEqual({ code: 'ended' })
  expect(await get(bens, ['a'])).toEqual({ value: [[2]] })

  await signOut(page)
  await expect(page.getByLabel('Username or email')).toBeVisible()
  await signInAs(page, 'anna')
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })
})

test('a store that was kept is closed while nobody is signed in and opens again for its person', async ({ page, context }) => {
  const beside = await context.newPage()
  const old = await openVault(beside)
  await put(old, { a: [1] })
  await steer(page, 'session=ranOut')
  await page.goto('/login')
  await expect(page.getByLabel('Username or email')).toBeVisible()
  expect(await get(old, ['a'])).toEqual({ code: 'unavailable' })
  expect((await heldIn(page)).values).toBe(1)

  await signInAs(page, 'anna')
  await expect.poll(() => get(old, ['a'])).toEqual({ value: [[1]] })
})

test('ending an old sign-in empties no store that a newer one holds, and ending the newer one does', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await steer(page, 'session=ranOut')
  await signInAnew(page, 'anna')
  await steer(page, 'session=endBefore')
  await page.goto('/files')
  await page.waitForLoadState('networkidle')
  expect((await heldIn(page)).values).toBe(1)
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })

  await steer(page, 'session=ranOut')
  await signInAnew(page, 'anna')
  await steer(page, 'session=ended')
  await page.goto('/login')
  await expect(page.getByLabel('Username or email')).toBeVisible()
  expect(await heldIn(page)).toEqual(EMPTY)
})

test('a store in use stays after years of sign-ins, each of which was ended later', async ({ page }) => {
  await page.clock.install({ time: new Date('2027-01-01T08:00:00Z') })
  await put(await openVault(page), { a: [1] })
  for (const day of ['2027-02-15', '2027-06-01', '2028-12-24']) {
    await page.clock.setFixedTime(new Date(`${day}T08:00:00Z`))
    await steer(page, 'session=ranOut')
    await signInAnew(page, 'anna')
    await steer(page, 'session=endBefore')
    await page.goto('/files')
    await page.waitForLoadState('networkidle')
  }
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })
})

test('a late answer of one tab does not clear a store that another tab began meanwhile', async ({ page, context }) => {
  await put(await openVault(page), { a: [1] })
  await steer(page, 'app=easel&is=gone')
  const late = await context.newPage()
  let release = () => {}
  const held = new Promise<void>((resolve) => (release = resolve))
  const answered = new Promise<void>((resolve) => {
    void late.route('**/device-stores', async (route) => {
      const response = await route.fetch()
      resolve()
      await held
      await route.fulfill({ response })
    })
  })
  await late.goto('/files')
  await answered

  await steer(page, 'app=easel&is=anew')
  const vault = await openVault(page)
  expect(await put(vault, { b: [2] })).toEqual({ value: 'kept' })
  const settled = late.waitForResponse('**/device-stores')
  release()
  await settled
  await painted(late)
  await heldIn(late)
  expect(await get(vault, ['a', 'b'])).toEqual({ value: [null, [2]] })
})

test('a session that was ended elsewhere empties the store when a page opens next', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await steer(page, 'session=ended')
  await page.goto('/login')
  await expect(page.getByLabel('Username or email')).toBeVisible()
  expect(await heldIn(page)).toEqual(EMPTY)
  await signInAs(page, 'anna')
  expect(await keys(await openVault(page))).toEqual({ value: [] })
})

test('an app that is switched off is not reached and one that is removed is emptied', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await steer(page, 'app=easel&is=off')
  expect(await get(await openVault(page), ['a'])).toEqual({ code: 'unavailable' })
  expect((await heldIn(page)).values).toBe(1)
  await steer(page, 'app=easel&is=open')
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })

  await steer(page, 'app=easel&is=gone')
  await page.goto('/files')
  await expect.poll(() => heldIn(page)).toEqual(EMPTY)
  await steer(page, 'app=easel&is=anew')
  expect(await keys(await openVault(page))).toEqual({ value: [] })
})

test('an app that loses its right reaches no store, and finds what it kept when the right is back', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await steer(page, 'app=easel&is=denied')
  const vault = await openVault(page)
  expect(await get(vault, ['a'])).toEqual({ code: 'unavailable' })
  expect(await put(vault, { a: [2] })).toEqual({ code: 'unavailable' })
  expect(await clear(vault)).toEqual({ code: 'unavailable' })
  await page.goto('/files')
  await page.waitForLoadState('networkidle')
  await steer(page, 'app=easel&is=open')
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })
})

test('an app that is updated keeps its store and one installed anew does not get it', async ({ page }) => {
  await put(await openVault(page), { a: [1] })
  await page.request.get('/__mock/plugins/update')
  expect(await get(await openVault(page), ['a'])).toEqual({ value: [[1]] })
  await steer(page, 'app=easel&is=anew')
  expect(await keys(await openVault(page))).toEqual({ value: [] })
})

test('a page that comes back from the memory of the browser after a sign-out reaches nothing', async ({ browserName, baseURL, launchOptions }) => {
  test.skip(browserName !== 'chromium', 'only Chromium lets a test turn this memory on')
  const browser = await chromium.launch({ ...launchOptions, ignoreDefaultArgs: ['--disable-back-forward-cache'] })
  const page = await browser.newPage({ baseURL, viewport: { width: 1440, height: 900 } })
  await enter(page)
  const vault = await openVault(page)
  await put(vault, { a: [1] })
  await vault.evaluate(`
    const codeOf = (work) => work.then(() => 'reached', ({ code }) => code)
    const reach = async ({ store, send }) => send('back', [await codeOf(store.get(['a'])), await codeOf(store.change({ put: { a: new Uint8Array(1) } }))])
    addEventListener('pageshow', ({ persisted }) => persisted && reach(window.surface))
  `)
  await signOut(page)
  await expect(page.getByLabel('Username or email')).toBeVisible()
  await page.context().setOffline(true)
  await page.goBack({ waitUntil: 'commit' })
  await expect(page.getByText('back ["ended","ended"]')).toBeVisible()
  expect(await heldIn(page)).toEqual(EMPTY)
  await browser.close()
})
