import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { RemoveAppDialog } from './RemoveAppDialog'

const router = vi.hoisted(() => ({ delete: vi.fn() }))

vi.mock('@inertiajs/react', () => ({ router, usePage: () => ({ props: { locale: 'en' } }) }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root

beforeEach(() => {
  router.delete.mockReset()
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const open = (keepsOnDevices = false) => act(async () => root.render(<RemoveAppDialog id="notes" name="Notes" keepsOnDevices={keepsOnDevices} onClose={() => undefined} />))

const press = (selector: string, text: string) =>
  act(async () => {
    const found = [...document.querySelectorAll<HTMLElement>(selector)].find((element) => element.textContent?.includes(text))
    if (!found) throw new Error(`no ${selector} says ${text}`)
    found.click()
  })

describe('RemoveAppDialog', () => {
  test('keeps the data unless the second choice is made', async () => {
    await open()

    await press('button', 'Uninstall')

    expect(router.delete).toHaveBeenCalledWith('/admin/apps/notes', expect.anything())
  })

  test('deletes only after choosing it, with the name of the app on the button', async () => {
    await open()

    await press('label', 'Delete everything Notes stored')
    await press('button', 'Uninstall and delete the data of Notes')

    expect(router.delete).toHaveBeenCalledWith('/admin/apps/notes?data=delete', expect.anything())
  })

  test('says with either choice that what an app keeps on devices is lost, and only for such an app', async () => {
    const lost = 'What Notes keeps on people’s devices is lost for good, also when you keep its data here.'
    await open()
    expect(document.body.textContent).not.toContain(lost)

    await open(true)
    expect(document.body.textContent).toContain(lost)
    await press('label', 'Delete everything Notes stored')
    expect(document.body.textContent).toContain(lost)
  })
})
