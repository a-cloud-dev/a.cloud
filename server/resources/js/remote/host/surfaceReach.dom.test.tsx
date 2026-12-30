import { afterEach, expect, test, vi } from 'vitest'
import { surfaceReach } from './surfaceReach.ts'

afterEach(() => {
  document.body.innerHTML = ''
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.useRealTimers()
})

function opened(clicked: boolean, open: (address: string) => boolean = () => false) {
  const frame = document.body.appendChild(document.createElement('iframe'))
  frame.focus()
  vi.stubGlobal('navigator', { userActivation: { isActive: clicked } })
  const saved: [string, string][] = []
  const made: Blob[] = []
  const gone: string[] = []
  vi.spyOn(URL, 'createObjectURL').mockImplementation((blob) => (blob instanceof Blob ? `blob:made-${made.push(blob)}` : ''))
  vi.spyOn(URL, 'revokeObjectURL').mockImplementation((url) => void gone.push(url))
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
    saved.push([this.getAttribute('href') ?? '', this.download])
  })
  const reach = surfaceReach({ frame: () => frame, focused: () => undefined, fileUrl: (name) => `/files/${name}`, open })
  return { reach, saved, made, gone }
}

test('saves bytes the surface made, under the name it gives, as a plain file', async () => {
  vi.useFakeTimers()
  const { reach, saved, made, gone } = opened(true)

  await reach.download('plan.pdf', new Blob(['%PDF'], { type: 'text/html' }))

  expect(saved).toEqual([['blob:made-1', 'plan.pdf']])
  expect([made[0]?.type, await made[0]?.text()]).toEqual(['application/octet-stream', '%PDF'])
  expect(gone).toEqual([])
  vi.runAllTimers()
  expect(gone).toEqual(['blob:made-1'])
})

test('still saves a file the element names', async () => {
  const { reach, saved } = opened(true)

  await reach.download('sample')

  expect(saved).toEqual([['/files/sample', '']])
})

test('saves nothing made by a surface without a click', async () => {
  const { reach, saved, made } = opened(false)

  await expect(reach.download('plan.pdf', new Blob(['x']))).rejects.toThrow('only right after')

  expect([saved, made]).toEqual([[], []])
})

test('an address of this cloud goes the way of every link of the app, one of elsewhere opens beside it', async () => {
  const own = vi.fn((address: string) => address.startsWith(location.origin))
  const { reach, saved } = opened(true, own)

  await reach.open(`${location.origin}/apps/mail/?compose=new`)
  expect(own).toHaveBeenCalledWith(`${location.origin}/apps/mail/?compose=new`)
  expect(saved).toEqual([])
  await reach.open('https://example.org/')
  expect(saved).toEqual([['https://example.org/', '']])
})

test('without a click no address is opened, not even one of this cloud', async () => {
  const own = vi.fn(() => true)
  const { reach } = opened(false, own)

  await expect(reach.open(`${location.origin}/apps/mail/?compose=new`)).rejects.toThrow('only right after')
  expect(own).not.toHaveBeenCalled()
})
