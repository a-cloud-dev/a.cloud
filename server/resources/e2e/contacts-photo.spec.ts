import { expect, test } from '@playwright/test'
import { PNG, unique } from './helpers'

test.skip(process.env.E2E_REAL !== '1', 'needs the real server')
test.use({ locale: 'en-US' })

test('a photo is cropped and stored with the contact', async ({ page }) => {
  const name = unique('Photo Person')
  const [first, last] = name.split(' ')
  await page.goto('/contacts?mode=new')
  await page.getByLabel('First name').fill(first ?? '')
  await page.getByLabel('Last name').fill(last ?? '')
  await page.getByRole('button', { name: 'Change photo' }).click()
  await page.getByRole('menuitem', { name: 'Add photo' }).click()
  await page.locator('input[type=file]').setInputFiles({ name: 'face.png', mimeType: 'image/png', buffer: PNG })
  await page.getByRole('dialog', { name: 'Adjust photo' }).getByRole('button', { name: 'Use photo' }).click()
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  const image = page.locator('img[src*="/photo"]').first()
  await expect(image).toBeVisible()
  const src = await image.getAttribute('src')
  expect((await page.request.get(src ?? '')).status()).toBe(200)
})

test('the arrow keys choose the part of the photo that is kept', async ({ page }) => {
  await page.goto('/contacts?mode=new')
  const halves = await page.evaluate(() => {
    const canvas = document.createElement('canvas')
    canvas.width = 400
    canvas.height = 200
    const context = canvas.getContext('2d')
    if (!context) throw new Error('no canvas')
    context.fillStyle = 'rgb(255, 0, 0)'
    context.fillRect(0, 0, 200, 200)
    context.fillStyle = 'rgb(0, 0, 255)'
    context.fillRect(200, 0, 200, 200)
    return canvas.toDataURL('image/png').split(',')[1] ?? ''
  })
  const edges = async () =>
    page.locator('img[src^="data:image/jpeg"]').first().evaluate(async (image) => {
      if (!(image instanceof HTMLImageElement)) throw new Error('no picture')
      await image.decode()
      const canvas = document.createElement('canvas')
      canvas.width = image.naturalWidth
      canvas.height = image.naturalHeight
      const context = canvas.getContext('2d')
      context?.drawImage(image, 0, 0)
      const at = (x: number) => {
        const [red = 0, , blue = 0] = context?.getImageData(x, 256, 1, 1).data ?? []
        return red > blue ? 'red' : 'blue'
      }
      return { width: image.naturalWidth, left: at(5), right: at(image.naturalWidth - 5) }
    })
  const crop = async (keys: () => Promise<void>) => {
    await page.getByRole('button', { name: 'Change photo' }).click()
    await page.getByRole('menuitem', { name: /^(Add|Replace) photo$|photo$/ }).first().click()
    await page.locator('input[type=file]').setInputFiles({ name: 'halves.png', mimeType: 'image/png', buffer: Buffer.from(halves, 'base64') })
    const dialog = page.getByRole('dialog', { name: 'Adjust photo' })
    await dialog.getByRole('group', { name: /arrow keys/ }).focus()
    await keys()
    await dialog.getByRole('button', { name: 'Use photo' }).click()
    await expect(dialog).toHaveCount(0)
  }
  await crop(async () => undefined)
  expect(await edges()).toEqual({ width: 512, left: 'red', right: 'blue' })
  await crop(async () => {
    for (let step = 0; step < 20; step += 1) await page.keyboard.press('ArrowRight')
  })
  expect(await edges()).toEqual({ width: 512, left: 'red', right: 'red' })
})
