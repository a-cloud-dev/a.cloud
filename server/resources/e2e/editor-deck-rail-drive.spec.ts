import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { putFile, row, seedWorkspace, signIn, unique } from './helpers'

function slideOrder(file: string): string[] {
  const part = (name: string) => execFileSync('unzip', ['-p', file, name], { encoding: 'utf8' })
  const ids = [...part('ppt/presentation.xml').matchAll(/<p:sldId\b[^>]*\br:id="([^"]+)"/g)].map((match) => match[1])
  const relationships = new Map([...part('ppt/_rels/presentation.xml.rels').matchAll(/<Relationship\b[^>]*>/g)].flatMap(([tag]) => {
    const id = tag.match(/\bId="([^"]+)"/)?.[1]
    const path = tag.match(/\bTarget="(?:\/ppt\/)?(slides\/[^"]+)"/)?.[1]
    return id && path ? [[id, path] as const] : []
  }))
  return ids.map((id) => {
    const path = relationships.get(id)
    if (!path) throw new Error(`Missing slide relationship: ${id}`)
    return part(`ppt/${path}`)
  })
}

test('reorder slides directly in the editor rail and reopen the saved PPTX', async ({ page }, testInfo) => {
  test.skip(process.env.E2E_REAL !== '1', 'Requires authenticated Drive and DeckCraft')
  await signIn(page)
  const { folderId } = await seedWorkspace(page, 'Rail reorder')
  const folder = `/files/folders/${folderId}`
  const name = `${unique('rail')}.pptx`
  await putFile(page, folderId, name, readFileSync('resources/e2e/fixtures/deck-quartalsbericht.pptx'), 'application/vnd.openxmlformats-officedocument.presentationml.presentation')
  await page.goto(folder)
  const open = async () => {
    await row(page, name).getByRole('button', { name, exact: true }).click()
    await expect(page.getByTestId('slide-thumb-3')).toBeVisible({ timeout: 90_000 })
  }
  await open()
  const item = (index: number) => page.getByTestId(`slide-item-${index}`)
  const thumb = (index: number) => page.getByTestId(`slide-thumb-${index}`)
  const source = await item(0).boundingBox()
  const target = await item(2).boundingBox()
  if (!source || !target) throw new Error('Slide thumbnails are missing')
  const first = await item(0).getAttribute('data-slide-id')
  const second = await item(1).getAttribute('data-slide-id')
  await page.mouse.move(source.x + 55, source.y + source.height / 2)
  await page.mouse.down()
  await page.mouse.move(target.x + 55, target.y + target.height - 8, { steps: 12 })
  await page.mouse.move(target.x + 56, target.y + target.height - 8)
  await expect(item(2)).toHaveAttribute('data-drop-side', 'after')
  const fileId = new URL(page.url()).pathname.split('/').pop()
  const save = () => page.waitForResponse((response) =>
    new URL(response.url()).pathname === `/office/${fileId}/bytes` && response.request().method() === 'PUT')
  const [dragged] = await Promise.all([save(), page.mouse.up()])
  expect(dragged.ok()).toBe(true)
  await expect(item(2)).toHaveAttribute('data-slide-id', first ?? '')
  await expect(item(0)).toHaveAttribute('data-slide-id', second ?? '')
  await expect(page.getByTestId('engine-canvas')).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)

  await thumb(2).click()
  const [keyMoved] = await Promise.all([save(), thumb(2).press('ControlOrMeta+ArrowUp')])
  expect(keyMoved.ok()).toBe(true)
  await expect(item(1)).toHaveAttribute('data-slide-id', first ?? '')
  await expect(thumb(1)).toBeFocused()

  await page.getByRole('button', { name: 'Back to Files' }).click()
  await page.waitForURL((url) => url.pathname === folder)
  await open()
  const content = await page.request.get(`/files/${fileId}/content`)
  expect(content.ok()).toBe(true)
  const saved = testInfo.outputPath('rail.pptx')
  writeFileSync(saved, await content.body())
  const slides = slideOrder(saved)
  expect(slides).toHaveLength(4)
  expect(slides[0]).toContain('Kennzahlen im')
  expect(slides[1]).toContain('Quartalsbericht')
  expect(slides[2]).toContain('Risiken und')
})
