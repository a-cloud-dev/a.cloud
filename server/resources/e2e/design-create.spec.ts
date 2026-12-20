import { expect, test } from '@playwright/test'
import { seedWorkspace, signIn } from './helpers'

test('Drive New and the palette offer Design only when its plugin can edit figcraft', async ({ page }) => {
  test.skip(process.env.E2E_REAL === '1', 'Uses the real client with availability fixture props')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Design files')
  const filePage = `/files/folders/${folderId}`
  const browserMenu = page.getByRole('button', { name: 'New', exact: true }).first()
  await page.goto(filePage)
  await browserMenu.click()
  await expect(page.getByRole('menuitem', { name: 'Design', exact: true })).toHaveCount(0)

  await page.route(`**${filePage}?design=available`, async (route) => {
    const response = await route.fetch()
    const html = (await response.text()).replace(/(<script data-page="app" type="application\/json">)(.*?)(<\/script>)/, (_, open, raw, close) => {
      const current = JSON.parse(raw)
      current.props.pluginEditors = [{
        pluginId: 'design', pluginVersion: '1.0.0', id: 'design', title: 'Design',
        mode: 'engine', entry: 'assets/design-worker.js', iconUrl: null, extensions: ['.figcraft'],
        mimeTypes: [], capabilities: ['view', 'edit', 'acloud-design-engine-v1'], access: { state: 'available' },
      }]
      return open + JSON.stringify(current) + close
    })
    await route.fulfill({ response, body: html })
  })
  await page.goto(`${filePage}?design=available`)
  await browserMenu.click()
  await expect(page.getByRole('menuitem', { name: 'Design', exact: true })).toHaveCount(1)
  await page.keyboard.press('Escape')

  await page.keyboard.press('ControlOrMeta+k')
  const palette = page.getByRole('dialog')
  await expect(palette.getByText('New: Design', { exact: true })).toBeVisible()
  await page.keyboard.press('Escape')

  await browserMenu.click()
  await expect(page.getByRole('menuitem', { name: 'Design', exact: true })).toHaveCount(1)
  await page.route('**/files/designs', (route) => route.abort())
  const submitted = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/files/designs'))
  await page.getByRole('menuitem', { name: 'Design', exact: true }).click()
  expect((await submitted).postDataJSON()).toEqual({ parentId: folderId, name: 'Untitled design' })
})
