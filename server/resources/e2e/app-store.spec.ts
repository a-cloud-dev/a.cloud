import { expect, test } from '@playwright/test'
import { signIn, unique } from './helpers'

test('admins open the App Store from the launcher and browse its sections', async ({ page }) => {
  await signIn(page)
  await page.getByRole('button', { name: 'Apps', exact: true }).click()
  await page.getByRole('link', { name: 'App Store', exact: true }).click()
  await expect(page).toHaveURL(/\/app-store$/)
  await expect(page.getByRole('heading', { name: 'Discover', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Wiki', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Projects', exact: true })).toBeVisible()
  const search = page.getByRole('searchbox', { name: 'Search apps', exact: true })
  await search.fill('wiki')
  await expect(page.getByRole('heading', { name: 'Projects', exact: true })).toHaveCount(0)
  await search.fill('nothing-matches-this')
  await expect(page.getByRole('heading', { name: 'No matching apps' })).toBeVisible()
  await page.getByRole('button', { name: 'Clear search' }).click()
  await page.getByRole('region', { name: 'Wiki', exact: true }).getByRole('button', { name: 'Preview & README' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')

  const storeNav = page.getByRole('navigation', { name: 'App Store', exact: true })
  await storeNav.getByRole('link', { name: 'Installed', exact: true }).click()
  await expect(page).toHaveURL(/view=installed$/)
  await expect(page.getByRole('heading', { name: 'Installed', exact: true })).toBeVisible()
  await storeNav.getByRole('link', { name: 'Sources', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Sources', exact: true })).toBeVisible()

  await page.goto('/admin')
  await expect(page.getByRole('navigation', { name: 'Admin', exact: true }).getByRole('link', { name: 'App Store', exact: true })).toHaveCount(0)
  await page.goto('/admin/store')
  await expect(page).toHaveURL(/\/app-store$/)

  await page.setViewportSize({ width: 390, height: 844 })
  await expect(storeNav.getByRole('link', { name: 'Installed', exact: true })).toBeVisible()
  await storeNav.getByRole('link', { name: 'Installed', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Installed', exact: true })).toBeVisible()
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390)
})

test('members cannot see or directly open the App Store', async ({ page, browser }) => {
  const username = unique('store-member').replace(' ', '-')
  const password = 'app-store-member-password'
  await signIn(page)
  await page.goto('/admin/users')
  await page.getByRole('button', { name: 'Add user' }).click()
  const form = page.getByRole('dialog', { name: 'Add user' })
  await form.getByLabel('Full name').fill('App Store Member')
  await form.getByLabel('Username').fill(username)
  await form.getByLabel('Password').fill(password)
  await form.getByRole('button', { name: 'Create user' }).click()
  await expect(page.getByRole('row', { name: new RegExp(username) })).toBeVisible()

  const context = await browser.newContext({ storageState: { cookies: [], origins: [] } })
  try {
    const member = await context.newPage()
    await signIn(member, username, password)
    await expect(member.getByRole('button', { name: /Account of App Store Member/ })).toBeVisible()
    await member.getByRole('button', { name: 'Apps', exact: true }).click()
    await expect(member.getByRole('link', { name: 'App Store', exact: true })).toHaveCount(0)
    expect((await member.goto('/app-store'))?.status()).toBe(403)
    expect((await member.goto('/admin/store'))?.status()).toBe(403)
  } finally {
    await context.close()
  }
})
