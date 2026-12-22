import { expect, test, type Page } from '@playwright/test'
import { ADMIN, unique, xsrf } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

type Node = { type: string; attrs?: Record<string, unknown>; marks?: { type: string; attrs?: Record<string, unknown> }[]; content?: Node[]; text?: string }
type Props = { config?: { types: { id: number; name: string }[] }; issue?: { description: Node | null; comments: { body: Node }[] } }

async function props(page: Page): Promise<Props> {
  const data: { props: Props } = await page.evaluate(() => JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}'))
  return data.props
}

async function newIssue(page: Page): Promise<void> {
  await page.goto('/projects')
  const headers = { 'X-XSRF-TOKEN': await xsrf(page), Accept: 'application/json' }
  const key = `T${Date.now().toString(36).toUpperCase().slice(-7)}`
  const created = await page.request.post('/projects', { data: { key, name: unique('Rich'), kind: 'kanban' }, headers, maxRedirects: 0 })
  expect(created.status(), await created.text()).toBeLessThan(400)
  await page.goto(`/projects/${key}/issues`)
  const typeId = (await props(page)).config?.types[0]?.id
  const issue = await page.request.post(`/projects/${key}/issues`, { data: { typeId, summary: 'Write the report', labels: [], componentIds: [], versionIds: [] }, headers })
  expect(issue.status(), await issue.text()).toBe(201)
  const made: { key: string } = await issue.json()
  await page.goto(`/projects/${key}/issues/${made.key}`)
}

function nodes(root: Node | null | undefined, type: string): Node[] {
  if (!root) return []
  return [...(root.type === type ? [root] : []), ...(root.content ?? []).flatMap((child) => nodes(child, type))]
}

const textOf = (node: Node | null | undefined): string => (node?.text ?? '') + (node?.content ?? []).map(textOf).join('')

test('an issue description is written with a heading and a checklist and survives a reload', async ({ page }) => {
  await newIssue(page)
  const section = page.locator('section').filter({ has: page.getByRole('heading', { name: 'Description' }) })
  await section.getByRole('button', { name: /^Click to write/ }).click()
  const field = section.getByRole('textbox', { name: 'Description' })
  await field.click()
  await section.getByRole('button', { name: 'Text style' }).click()
  await page.keyboard.type('Goal')
  await page.keyboard.press('Enter')
  await section.getByRole('button', { name: 'Checklist' }).click()
  await page.keyboard.type('Draft')
  await page.keyboard.press('Enter')
  await page.keyboard.type('Review')
  await field.locator('[data-check]').first().click({ position: { x: 6, y: 10 } })
  await expect(field.locator('[data-check="done"]')).toHaveText('Draft')
  await section.getByRole('button', { name: 'Save' }).click()
  await expect(section.getByRole('button', { name: 'Save' })).toBeHidden()
  await page.reload()
  const doc = (await props(page)).issue?.description
  expect(nodes(doc, 'heading').map((node) => [textOf(node), node.attrs?.level])).toEqual([['Goal', 2]])
  expect(nodes(doc, 'paragraph').map(textOf)).toEqual(['Draft', 'Review'])
  expect(nodes(doc, 'paragraph').map((node) => node.attrs?.list).filter(Boolean)).toEqual([expect.objectContaining({ text: '☑' }), expect.objectContaining({ text: '☐' })])
  const reading = section.locator('.ProseMirror')
  await expect(reading).toHaveAttribute('contenteditable', 'false')
  await expect(reading.locator('h2')).toHaveCSS('font-size', '21.3333px')
})

test('an issue description suggests the people of the project', async ({ page }) => {
  await newIssue(page)
  const section = page.locator('section').filter({ has: page.getByRole('heading', { name: 'Description' }) })
  await section.getByRole('button', { name: /^Click to write/ }).click()
  await section.getByRole('textbox', { name: 'Description' }).click()
  await page.keyboard.type('@')
  await expect(page.getByRole('listbox', { name: 'Suggestions' }).getByRole('option', { name: `${ADMIN.name} (@${ADMIN.login})` })).toBeVisible()
  await page.keyboard.press('Enter')
  await section.getByRole('button', { name: 'Save' }).click()
  await expect(section.locator('.ProseMirror[contenteditable="false"]')).toHaveText(`@${ADMIN.login} `)
})

test('cancelling keeps the old description, clearing it stores nothing', async ({ page }) => {
  await newIssue(page)
  const section = page.locator('section').filter({ has: page.getByRole('heading', { name: 'Description' }) })
  const field = section.getByRole('textbox', { name: 'Description' })
  const open = async () => {
    await section.getByRole('button', { name: /^Click to write/ }).click()
    await field.click()
  }
  await open()
  await page.keyboard.type('Dropped')
  await section.getByRole('button', { name: 'Cancel' }).click()
  await open()
  await expect(field).toHaveText('')
  await page.keyboard.type('Kept')
  await page.keyboard.press('Control+Enter')
  await expect(section.locator('.ProseMirror')).toHaveText('Kept')
  await expect(section.locator('.ProseMirror')).toHaveAttribute('contenteditable', 'false')
  await section.locator('.ProseMirror').click()
  await field.click()
  await page.keyboard.press('Control+a')
  await page.keyboard.press('Backspace')
  await section.getByRole('button', { name: 'Save' }).click()
  await expect(section.getByRole('button', { name: /^Click to write/ })).toBeVisible()
  await page.reload()
  expect((await props(page)).issue).toMatchObject({ description: null })
})

test('a comment with bold text and a link is posted and the field empties', async ({ page }) => {
  await newIssue(page)
  await page.getByRole('tabpanel').or(page.locator('main, body')).first().waitFor()
  await page.getByRole('button', { name: /^Click to write/ }).last().click()
  const field = page.getByRole('textbox', { name: 'Add a comment' })
  await field.click()
  await page.getByRole('button', { name: 'Bold' }).click()
  await page.keyboard.type('Important')
  await page.getByRole('button', { name: 'Bold' }).click()
  await page.keyboard.type(' read ')
  page.once('dialog', (dialog) => void dialog.accept('https://example.com/a'))
  await page.getByRole('toolbar', { name: 'Formatting' }).getByRole('button', { name: 'Link', exact: true }).click()
  await expect(field.locator('a')).toHaveAttribute('href', 'https://example.com/a')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.locator('.ProseMirror[contenteditable="false"]')).toHaveText('Important read https://example.com/a')
  await expect(page.getByRole('button', { name: /^Click to write/ })).toHaveCount(2)
  await page.reload()
  const body = (await props(page)).issue?.comments[0]?.body
  expect(nodes(body, 'text').map((node) => [node.text, node.marks?.map((mark) => mark.type) ?? []])).toEqual([['Important', ['bold']], [' read ', []], ['https://example.com/a', ['link']]])
})
