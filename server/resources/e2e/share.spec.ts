import { SIGNED_OUT, expect, test } from './fixtures'
import { row, seedWorkspace, signIn, unique } from './helpers'

test('share dialog: add a person, create a protected link, open it as a guest', async ({ page, browser }) => {
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Share')
  const second = unique('colleague').replace(' ', '-')
  await page.goto('/admin/users')
  await page.getByRole('button', { name: 'Add user' }).click()
  const create = page.getByRole('dialog', { name: 'Add user' })
  await create.getByLabel('Full name').fill('Casey Colleague')
  await create.getByLabel('Username').fill(second)
  await create.getByLabel('Password').fill('another-long-password')
  await create.getByRole('button', { name: 'Create user' }).click()
  await expect(page.getByText('Casey Colleague').first()).toBeVisible()

  await page.goto(`/files/folders/${folderId}`)
  await row(page, /notes\.txt/).click()
  await page.getByRole('button', { name: 'Share', exact: true }).first().click()
  const dialog = page.getByRole('dialog', { name: /Share “notes\.txt”/ })
  await dialog.getByRole('combobox', { name: 'Add people or groups' }).fill('Casey')
  await dialog.getByRole('option', { name: /Casey Colleague/ }).click()
  await expect(dialog.getByText('Casey Colleague')).toBeVisible()
  await dialog.getByRole('button', { name: 'Role of Casey Colleague' }).click()
  await page.getByRole('menuitem', { name: /^Editor/ }).click()

  await dialog.getByRole('button', { name: 'General access' }).click()
  await page.getByRole('menuitem', { name: 'Anyone with the link' }).click()
  await expect(dialog.getByRole('button', { name: 'Copy link' })).toBeVisible()
  await dialog.getByRole('switch', { name: 'Protect with a password' }).click()
  await dialog.getByLabel('New password').fill('open sesame')
  await dialog.getByRole('button', { name: 'Save' }).click()
  await expect(dialog.getByRole('switch', { name: 'Protect with a password' })).toBeChecked()
  await expect(dialog.getByRole('textbox', { name: 'Change', exact: true })).toBeVisible()
  await dialog.getByRole('button', { name: 'Copy link' }).click()

  const shares: { grantee: { kind: string; url?: string } }[] = await (
    await page.request.get(`/files/${await noteId(page, folderId)}/shares`, { headers: { Accept: 'application/json' } })
  ).json()
  const url = shares.find((share) => share.grantee.kind === 'link')?.grantee.url
  if (!url) throw new Error('no link share')

  const guest = await browser.newContext({ baseURL: page.url().split('/files')[0], storageState: SIGNED_OUT })
  const guestPage = await guest.newPage()
  await guestPage.goto(url)
  await expect(guestPage.getByRole('heading', { name: 'This link is password protected' }).first()).toBeVisible()
  await guestPage.getByLabel('Password').fill('wrong')
  await guestPage.getByRole('button', { name: 'Open' }).click()
  await expect(guestPage.getByRole('alert').or(guestPage.getByText(/wrong|invalid|incorrect/i)).first()).toBeVisible()
  await guestPage.getByLabel('Password').fill('open sesame')
  await guestPage.getByRole('button', { name: 'Open' }).click()
  await expect(guestPage.getByRole('link', { name: /Download/ }).or(guestPage.getByRole('button', { name: /Download/ })).first()).toBeVisible()
  await guest.close()
})

async function noteId(page: import('@playwright/test').Page, folderId: number): Promise<number> {
  const listing: { entries: { id: number; name: string }[] } = await (await page.request.get(`/files/folders/${folderId}/children`, { headers: { Accept: 'application/json' } })).json()
  const note = listing.entries.find((entry) => entry.name === 'notes.txt')
  if (!note) throw new Error('note missing')
  return note.id
}
