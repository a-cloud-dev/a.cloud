import { expect, test, type Page } from '@playwright/test'
import { enter } from './shell.ts'
import { act, clear, EMPTY, heldIn, openVault, put, saying, signOut, steer } from './vault.ts'

const question = (page: Page) => page.getByRole('dialog', { name: 'Sign out of this browser?' })
const signInPage = (page: Page) => expect(page.getByLabel('Username or email')).toBeVisible()

test.beforeEach(async ({ page }) => enter(page))

test('one question before the sign-out says what every app wants known, and signs out anyway', async ({ page }) => {
  const cabinet = await openVault(page, '/apps/cabinet')
  await put(cabinet, { a: [1] })
  await saying(cabinet, '<b>Drafts</b> are lost.')
  const easel = await openVault(page)
  await put(easel, { a: [1] })
  expect(await saying(easel, 'Without your recovery key old messages are lost.')).toEqual({ value: 'said' })

  await signOut(page)
  await expect(question(page).getByRole('listitem')).toHaveText(['Cabinet: <b>Drafts</b> are lost.', 'Easel: Without your recovery key old messages are lost.'])
  await question(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(question(page)).toBeHidden()
  expect((await heldIn(page)).stores).toBe(2)

  await signOut(page)
  await question(page).getByRole('button', { name: 'Sign out anyway' }).click()
  await signInPage(page)
  expect(await heldIn(page)).toEqual(EMPTY)
})

test('nothing is asked when the store is empty, the sentence was taken back or the store began anew', async ({ page }) => {
  const easel = await openVault(page)
  await saying(easel, 'Lost.')
  await signOut(page)
  await signInPage(page)

  await enter(page)
  const again = await openVault(page)
  await put(again, { a: [1] })
  await saying(again, 'Lost.')
  await clear(again)
  await put(again, { a: [1] })
  await signOut(page)
  await signInPage(page)

  await enter(page)
  const last = await openVault(page)
  await put(last, { a: [1] })
  await saying(last, 'Lost.')
  await saying(last, null)
  await signOut(page)
  await signInPage(page)
})

test('a sentence that is no plain line is refused', async ({ page }) => {
  const easel = await openVault(page)
  for (const sentence of ['', 'a'.repeat(201), 'one\ntwo', 'a\u202eb']) expect(await saying(easel, sentence)).toEqual({ code: 'invalid' })
  expect(await act(easel, 'await store.beforeSignOut(7)')).toEqual({ code: 'invalid' })
})

test('a sign-out goes on when the question cannot be loaded, and none is asked after an end from elsewhere', async ({ page, context }) => {
  const beside = await context.newPage()
  const easel = await openVault(beside)
  await put(easel, { a: [1] })
  await saying(easel, 'Lost.')
  void beside.evaluate(() => {
    for (;;) performance.now()
  }).catch(() => undefined)
  await page.route(/SignOutQuestion/, () => undefined)
  await page.goto('/files')
  await signOut(page)
  await signInPage(page)
  await expect(question(page)).toHaveCount(0)

  await enter(page)
  await put(await openVault(page), { a: [1] })
  await steer(page, 'session=ended')
  await page.goto('/files')
  await signInPage(page)
  await expect(page.getByRole('dialog')).toHaveCount(0)
})
