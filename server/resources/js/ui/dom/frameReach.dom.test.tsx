import { afterEach, describe, expect, test, vi } from 'vitest'
import { focusFrame, isInFront, offerFocus, openOutside, wasClickedIn } from './frameReach'

afterEach(() => {
  document.body.innerHTML = ''
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.useRealTimers()
})

const page = (inside: string) => {
  document.body.innerHTML = `<input id="search"><div data-slot="page">${inside}<input id="formula"><iframe></iframe></div>`
  const frame = document.querySelector('iframe')
  if (!frame) throw new Error('no frame')
  return frame
}

const field = (id: string) => {
  const found = document.getElementById(id)
  if (!(found instanceof HTMLInputElement)) throw new Error(`no field ${id}`)
  return found
}

const enter = (id: string) => field(id).dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))

describe('focus a surface takes when it has loaded', () => {
  test.each(['<div role="menu" id="layer"></div>', '<div role="dialog" id="layer"></div>', '<div role="listbox" data-slot="popover-content" id="layer"></div>'])('waits for %s', (layer) => {
    vi.useFakeTimers()
    const frame = page('')
    const focused = vi.fn()
    document.body.insertAdjacentHTML('beforeend', layer)
    offerFocus(frame, focused)
    vi.advanceTimersByTime(300)
    expect(focused).not.toHaveBeenCalled()

    document.getElementById('layer')?.remove()
    vi.runAllTimers()
    expect(focused).toHaveBeenCalledOnce()
  })

  test('is not taken from somebody who types, also after a line was entered', () => {
    vi.useFakeTimers()
    const frame = page('')
    const focused = vi.fn()
    field('formula').focus()
    enter('formula')
    field('formula').dispatchEvent(new Event('input', { bubbles: true }))
    offerFocus(frame, focused)
    vi.runAllTimers()

    expect(focused).not.toHaveBeenCalled()
    expect(document.activeElement).toBe(field('formula'))
  })
})

describe('focus from the page into a surface', () => {
  test('leaves a field of the page but not the search of the shell', () => {
    vi.useFakeTimers()
    const frame = page('')
    const focused = vi.fn()

    field('search').focus()
    focusFrame(frame, focused)
    vi.runAllTimers()
    expect(focused).not.toHaveBeenCalled()
    expect(document.activeElement).toBe(field('search'))

    field('formula').focus()
    focusFrame(frame, focused)
    vi.runAllTimers()
    expect(focused).not.toHaveBeenCalled()

    enter('formula')
    focusFrame(frame, focused)
    expect(focused).toHaveBeenCalledOnce()
    expect(document.activeElement).toBe(frame)
  })

  test('gives up when something opens over the page while it waits', () => {
    vi.useFakeTimers()
    const frame = page('')
    const focused = vi.fn()
    field('formula').focus()
    focusFrame(frame, focused)

    document.body.insertAdjacentHTML('beforeend', '<div role="dialog" id="palette"></div>')
    vi.advanceTimersByTime(300)
    document.getElementById('palette')?.remove()
    enter('formula')
    vi.runAllTimers()

    expect(focused).not.toHaveBeenCalled()
  })

  test('waits for a dialog that was open and closes', () => {
    vi.useFakeTimers()
    const frame = page('')
    const focused = vi.fn()
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog" id="closing"></div>')
    focusFrame(frame, focused)

    document.getElementById('closing')?.remove()
    vi.runAllTimers()

    expect(focused).toHaveBeenCalledOnce()
  })

  test('is refused to a surface behind a dialog', () => {
    const frame = page('')
    expect(isInFront(frame)).toBe(true)
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog"><button>ok</button></div>')
    expect(isInFront(frame)).toBe(false)
  })

  test('is refused to a surface that is inert', () => {
    const frame = page('')
    frame.parentElement?.setAttribute('inert', '')
    expect(isInFront(frame)).toBe(false)
  })
})

describe('leaving the cloud from a surface', () => {
  test('takes a click that went into the surface', () => {
    const frame = page('')
    vi.stubGlobal('navigator', { userActivation: { isActive: true } })
    expect(wasClickedIn(frame)).toBe(false)
    frame.focus()
    expect(wasClickedIn(frame)).toBe(true)
    vi.stubGlobal('navigator', { userActivation: { isActive: false } })
    expect(wasClickedIn(frame)).toBe(false)
  })

  test('opens the three kinds of address without telling where from', () => {
    const clicked: HTMLAnchorElement[] = []
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
      clicked.push(this)
    })

    openOutside('https://example.org/a')
    openOutside('mailto:ada@example.org')
    expect(clicked.map((link) => [link.href, link.target, link.rel])).toEqual([
      ['https://example.org/a', '_blank', 'noopener noreferrer'],
      ['mailto:ada@example.org', '', 'noopener noreferrer'],
    ])
    for (const address of ['http://example.org', 'javascript:alert(1)', '/files', 'data:text/html,x']) expect(() => openOutside(address)).toThrow()
    expect(clicked).toHaveLength(2)
  })
})

test('a docked window is not in the way, and a window that is away is not in front', () => {
  const frame = page('')
  document.body.insertAdjacentHTML('beforeend', '<div role="dialog" data-slot="dock-window"><iframe id="docked"></iframe></div>')
  const docked = document.getElementById('docked')
  if (!docked) throw new Error('no docked frame')
  expect(isInFront(frame)).toBe(true)
  expect(isInFront(docked)).toBe(true)
  docked.parentElement?.setAttribute('data-away', 'true')
  expect(isInFront(docked)).toBe(false)
})

test('automatic focus waits for the frame window to accept the keyboard', () => {
  vi.useFakeTimers()
  const frame = page('')
  const focused = vi.fn()
  const focus = vi.fn().mockImplementationOnce(() => undefined).mockImplementation(() => frame.focus())
  Object.defineProperty(frame, 'contentWindow', { value: { focus } })
  offerFocus(frame, focused)
  expect(document.activeElement).not.toBe(frame)
  expect(focused).not.toHaveBeenCalled()
  vi.runAllTimers()
  expect(focused).toHaveBeenCalledOnce()
  expect(document.activeElement).toBe(frame)
})
