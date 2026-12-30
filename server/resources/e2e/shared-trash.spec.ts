import { expect, test } from './fixtures'
import { createPerson, makeFolder, putFile, rootFolderId, row, signIn, unique, xsrf } from './helpers'

test('a delete in a folder of someone else offers no undo and names whose trash it is', async ({ page, browser, baseURL }) => {
  await signIn(page)
  const login = unique('ben').replace(' ', '-')
  const ben = { login, name: 'Ben Borrower', password: 'correct-horse-battery-staple' }
  await createPerson(page.request, ben)
  const folder = await makeFolder(page, await rootFolderId(page), unique('Plans'))
  await putFile(page, folder, 'draft.txt', 'draft')
  const headers = { 'X-XSRF-TOKEN': await xsrf(page), Accept: 'application/json' }
  const found = await (await page.request.get(`/share-targets?q=${login}`, { headers })).json()
  const shared = await page.request.post(`/files/${folder}/shares`, { headers, data: { grantee: { kind: 'user', id: found.people[0].id }, role: 'editor', expiresAt: null, password: null } })
  expect(shared.ok(), await shared.text()).toBe(true)

  const context = await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } })
  const other = await context.newPage()
  await signIn(other, ben.login, ben.password)
  await expect(other.getByRole('button', { name: 'Account of Ben Borrower' })).toBeVisible()
  await other.goto(`/files/folders/${folder}`)
  await row(other, /draft\.txt/).click()
  await other.keyboard.press('Delete')

  await expect(other.getByText('Moved to Ada Admin’s trash')).toBeVisible()
  await expect(other.getByRole('button', { name: 'Undo' })).toHaveCount(0)
  await context.close()
})
