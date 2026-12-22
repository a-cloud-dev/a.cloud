import { expect, test, type Page } from '@playwright/test'
import { PNG, unique, xsrf } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')

type Node = { type: string; attrs?: Record<string, unknown>; marks?: { type: string; attrs?: Record<string, unknown> }[]; content?: Node[]; text?: string }
type Props = { space?: { id: number }; page?: { id: number; model?: { doc: Node } } }

async function props(page: Page): Promise<Props> {
  const data: { props: Props } = await page.evaluate(() => JSON.parse(document.querySelector('script[data-page="app"]')?.textContent ?? '{}'))
  return data.props
}

async function post(page: Page, url: string, data: unknown): Promise<string> {
  const answer = await page.request.post(url, { data, headers: { 'X-XSRF-TOKEN': await xsrf(page), Accept: 'text/html' }, maxRedirects: 0 })
  expect([302, 303], await answer.text()).toContain(answer.status())
  return answer.headers().location ?? ''
}

async function newPage(page: Page, title: string): Promise<number> {
  await page.goto('/wiki')
  await page.goto(await post(page, '/wiki/spaces', { key: `T${Date.now().toString(36).toUpperCase().slice(-7)}`, name: unique('Space'), description: '', emoji: '', color: '', starter: null, defaultRole: null, locale: 'en' }))
  const space = (await props(page)).space?.id
  await page.goto(await post(page, `/wiki/spaces/${space}/pages`, { parentId: null, title, template: null, locale: 'en' }))
  return Number(/pages\/(\d+)/.exec(page.url())?.[1])
}

function nodes(root: Node | undefined, type: string): Node[] {
  if (!root) return []
  return [...(root.type === type ? [root] : []), ...(root.content ?? []).flatMap((child) => nodes(child, type))]
}

const textOf = (node: Node | undefined): string => (node?.text ?? '') + (node?.content ?? []).map(textOf).join('')

async function slash(page: Page, query: string, option: string): Promise<void> {
  await page.keyboard.type(`/${query}`)
  await page.getByRole('listbox', { name: 'Insert element' }).getByRole('option', { name: option }).first().click()
}

async function publish(page: Page): Promise<Node | undefined> {
  await page.getByRole('button', { name: 'Publish', exact: true }).click()
  await page.getByRole('dialog').getByRole('button', { name: /^Publish/ }).click()
  await expect(page).toHaveURL(/\/wiki\/pages\/\d+$/)
  await page.reload()
  return (await props(page)).page?.model?.doc
}

test('a wiki page keeps headings, lists, panels, tables, code, images and links from the editor to the published page', async ({ page }) => {
  await newPage(page, unique('Rich'))
  const canvas = page.getByRole('textbox', { name: 'Page content' })
  await canvas.click()
  await slash(page, 'h1', 'Heading 1')
  await page.keyboard.type('Overview')
  await page.keyboard.press('Enter')
  await page.keyboard.type('Plain ')
  await page.keyboard.press('Control+b')
  await page.keyboard.type('bold')
  await page.keyboard.press('Control+b')
  await page.keyboard.press('Enter')
  await page.keyboard.type('- first')
  await page.keyboard.press('Enter')
  await page.keyboard.type('second')
  await page.keyboard.press('Enter')
  await page.keyboard.press('Enter')
  await slash(page, 'info', 'Info panel')
  await page.keyboard.type('Careful')
  await page.keyboard.press('Control+End')
  await slash(page, 'code', 'Code block')
  await page.keyboard.type('let a = 1')
  await page.keyboard.press('Control+End')
  await slash(page, 'toc', 'Table of contents')
  await page.keyboard.press('Control+End')
  await slash(page, 'status', 'Status')
  await page.getByRole('dialog', { name: 'Insert status' }).getByLabel('Label').fill('Ready')
  await page.getByRole('dialog').getByRole('button', { name: 'Insert' }).click()
  await expect(canvas).toBeFocused()
  await page.keyboard.press('Control+End')
  await page.keyboard.press('Enter')
  const chooser = page.waitForEvent('filechooser')
  await slash(page, 'attach', 'Image or file')
  await (await chooser).setFiles({ name: 'dot.png', mimeType: 'image/png', buffer: PNG })
  await expect(canvas.getByRole('img', { name: 'dot.png' })).toBeVisible()
  await expect(canvas.locator('[data-marker="•"]')).toHaveCount(2)
  const doc = await publish(page)
  expect(nodes(doc, 'heading').map(textOf)).toEqual(['Overview'])
  expect(nodes(doc, 'text').find((node) => node.text === 'bold')?.marks?.map((mark) => mark.type)).toEqual(['bold'])
  expect(nodes(doc, 'paragraph').filter((node) => node.attrs?.list).map(textOf)).toEqual(['first', 'second'])
  expect(nodes(doc, 'panel').map((node) => [node.attrs?.kind, textOf(node)])).toEqual([['info', 'Careful']])
  expect(nodes(doc, 'codeBlock').map(textOf)).toEqual(['let a = 1'])
  expect(nodes(doc, 'toc')[0]?.attrs?.items).toEqual([{ id: '0', text: 'Overview', level: 1 }])
  expect(nodes(doc, 'status').map((node) => node.attrs?.text)).toEqual(['Ready'])
  expect(nodes(doc, 'image')[0]?.attrs?.src).toMatch(/^\/wiki\/attachments\/\d+/)
  const reading = page.locator('.ProseMirror')
  await expect(reading.getByRole('heading', { name: 'Overview' })).toBeVisible()
  await expect(reading).toHaveAttribute('contenteditable', 'false')
  await expect(reading.getByRole('img', { name: 'dot.png' })).toBeVisible()
})

test('a wiki table is edited with its bar, its handles and undo', async ({ page }) => {
  await newPage(page, unique('Table'))
  const canvas = page.getByRole('textbox', { name: 'Page content' })
  await canvas.click()
  await page.getByRole('toolbar', { name: 'Formatting' }).getByRole('button', { name: 'Table', exact: true }).click()
  await page.keyboard.type('Name')
  await page.keyboard.press('Tab')
  await page.keyboard.type('Owner')
  const bar = page.getByRole('toolbar', { name: 'Table' })
  await expect(bar.getByRole('button')).toHaveCount(7)
  await expect(bar.getByRole('button', { name: 'Merge cells', exact: true })).toBeDisabled()
  await expect(bar.getByRole('button', { name: 'Cell colour' })).toHaveAttribute('tabindex', '0')
  await bar.getByRole('button', { name: 'Header row' }).click()
  await bar.getByRole('button', { name: 'Cell colour' }).click()
  await page.getByRole('dialog', { name: 'Cell colour' }).getByLabel('Custom colour (hex)').fill('ceead6')
  await page.getByRole('button', { name: 'Use this colour' }).click()
  await expect(canvas.locator('tr').first().locator('td').nth(1)).toHaveCSS('background-color', 'rgb(206, 234, 214)')
  await page.getByRole('button', { name: 'Insert row' }).last().click({ force: true })
  await expect(canvas.locator('tr')).toHaveCount(4)
  await page.getByRole('toolbar', { name: 'Formatting' }).getByRole('button', { name: 'Undo' }).click()
  await expect(canvas.locator('tr')).toHaveCount(3)
  await page.getByRole('separator', { name: 'Column 2' }).click()
  await expect(canvas.locator('.selectedCell')).toHaveCount(3)
  await bar.getByRole('button', { name: 'Merge cells', exact: true }).click()
  await expect(canvas.locator('td[rowspan="3"]')).toHaveCount(1)
  const doc = await publish(page)
  expect(nodes(doc, 'tableRow')).toHaveLength(3)
  expect(nodes(doc, 'tableRow')[0]?.attrs?.header).toBe(true)
  expect(nodes(doc, 'tableCell').some((cell) => cell.attrs?.rowspan === 3)).toBe(true)
})

test('a wiki editor links pages, mentions people and refuses script links', async ({ page }) => {
  const target = unique('Zielseite')
  await newPage(page, target)
  await page.getByRole('textbox', { name: 'Page content' }).click()
  await page.keyboard.type('Target')
  await publish(page)
  await newPage(page, unique('Links'))
  const canvas = page.getByRole('textbox', { name: 'Page content' })
  await canvas.click()
  await page.keyboard.type('See [[Ziels')
  await page.getByRole('listbox', { name: 'Link to a page' }).getByRole('option', { name: target }).click()
  await page.keyboard.type('site')
  await page.keyboard.press('Shift+Control+ArrowLeft')
  const format = page.getByRole('toolbar', { name: 'Format selection' })
  await format.getByRole('button', { name: 'Link', exact: true }).click()
  const dialog = page.getByRole('dialog', { name: 'Link' })
  await dialog.getByLabel('Link address').fill('javascript:alert(1)')
  await expect(dialog.getByText('Only http, https, mailto and tel addresses are allowed.')).toBeVisible()
  await expect(dialog.getByRole('button', { name: 'Apply' })).toBeDisabled()
  await dialog.getByLabel('Link address').fill('example.com')
  await dialog.getByRole('button', { name: 'Apply' }).click()
  const doc = await publish(page)
  const links = nodes(doc, 'text').flatMap((node) => (node.marks ?? []).filter((mark) => mark.type === 'link').map((mark) => [node.text, mark.attrs?.href]))
  expect(links).toEqual([[target, expect.stringMatching(/^\/wiki\/pages\/\d+$/)], ['site', 'https://example.com']])
})

test('selected text on a wiki page takes a comment and shows its anchor', async ({ page }) => {
  await newPage(page, unique('Comment'))
  await page.getByRole('textbox', { name: 'Page content' }).click()
  await page.keyboard.type('Discuss this')
  await publish(page)
  await page.locator('.ProseMirror p').first().dblclick()
  await page.getByRole('toolbar', { name: 'Format selection' }).getByRole('button', { name: 'Comment', exact: true }).click()
  await page.getByRole('textbox', { name: 'Comment on the selected text' }).or(page.getByRole('textbox', { name: 'Add a comment' })).first().fill('Why?')
  await page.getByRole('button', { name: 'Post' }).click()
  await expect(page.locator('.ProseMirror [data-comment]')).toHaveText(/^(Discuss|this) ?$/)
})
