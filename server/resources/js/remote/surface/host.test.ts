import { describe, expect, test, vi } from 'vitest'
import { colour, number, section, text } from '@a-cloud/ui/surface'
import { MESSAGES_PER_SECOND, SURFACE_CALLS_AT_ONCE, SURFACE_HELD_MESSAGES } from '../limits.ts'
import { StoreRefused } from '../host/device/refused.ts'
import { createSurfaceRoutes } from '../host/surfaceRoutes.ts'
import { createSurfaceHost, type SurfaceHandlers } from './host.ts'

function opened() {
  const channel = new MessageChannel()
  const handlers = {
    send: vi.fn<SurfaceHandlers['send']>(),
    ask: vi.fn<SurfaceHandlers['ask']>(async () => 'edit'),
    shortcut: vi.fn<SurfaceHandlers['shortcut']>(),
    coreKey: vi.fn<SurfaceHandlers['coreKey']>(),
    typed: vi.fn<SurfaceHandlers['typed']>(),
    read: vi.fn<SurfaceHandlers['read']>(async () => new ArrayBuffer(2)),
    preview: vi.fn<SurfaceHandlers['preview']>(async () => null),
    upload: vi.fn<SurfaceHandlers['upload']>(async () => 'u1'),
    fontList: vi.fn<SurfaceHandlers['fontList']>(async () => []),
    font: vi.fn<SurfaceHandlers['font']>(async () => [{ unicodeRange: 'U+0000-00FF', bytes: new ArrayBuffer(3) }]),
    open: vi.fn<SurfaceHandlers['open']>(async () => undefined),
    download: vi.fn<SurfaceHandlers['download']>(async () => undefined),
    live: vi.fn(async () => null),
    started: vi.fn<SurfaceHandlers['started']>(),
    painted: vi.fn<SurfaceHandlers['painted']>(),
    writing: vi.fn<SurfaceHandlers['writing']>(),
    left: vi.fn<SurfaceHandlers['left']>(),
    stood: vi.fn<SurfaceHandlers['stood']>(),
    scrolled: vi.fn<SurfaceHandlers['scrolled']>(),
    store: vi.fn<SurfaceHandlers['store']>(async () => null),
    height: vi.fn<SurfaceHandlers['height']>(),
    fail: vi.fn<SurfaceHandlers['fail']>(),
  }
  const replies: unknown[] = []
  channel.port2.onmessage = ({ data }) => replies.push(data)
  createSurfaceHost(channel.port1, handlers)
  return { frame: channel.port2, handlers, replies }
}

describe('a surface host', () => {
  test('passes on what a surface may send and answers its requests', async () => {
    const { frame, handlers, replies } = opened()

    frame.postMessage({ t: 'send', type: 'said', data: { words: 'hello' } })
    frame.postMessage({ t: 'read', id: 1, name: 'document' })
    frame.postMessage({ t: 'upload', id: 2, name: 'a.png', blob: new Blob(['x']) })

    await vi.waitFor(() => expect(replies).toHaveLength(2))
    expect(handlers.send).toHaveBeenCalledWith('said', { words: 'hello' })
    expect(replies).toContainEqual({ t: 'reply', id: 2, value: 'u1' })
    expect(handlers.fail).not.toHaveBeenCalled()
  })

  test('says the code of a refusal of the store and never counts a wait for a lock', async () => {
    const { frame, handlers, replies } = opened()
    handlers.store.mockImplementation((op) => (op === 'lock' ? new Promise(() => undefined) : op === 'get' ? Promise.resolve([null, { bytes: new ArrayBuffer(1) }]) : Promise.reject(new StoreRefused('full'))))

    for (let id = 1; id <= SURFACE_CALLS_AT_ONCE + 1; id += 1) frame.postMessage({ t: 'store', id, op: 'lock', data: `l${id}` })
    frame.postMessage({ t: 'store', id: 20, op: 'change', data: { person: 2 } })
    frame.postMessage({ t: 'store', id: 21, op: 'get', data: ['a', 'b'] })

    await vi.waitFor(() => expect(replies).toHaveLength(2))
    expect(replies).toContainEqual({ t: 'reply', id: 20, error: 'the store is full', code: 'full' })
    expect(replies).toContainEqual({ t: 'reply', id: 21, value: [null, { bytes: new ArrayBuffer(1) }] })
    expect(handlers.fail).not.toHaveBeenCalled()
  })

  test('passes on bytes a surface made for the device', async () => {
    const { frame, handlers, replies } = opened()

    frame.postMessage({ t: 'download', id: 1, name: 'plan.pdf', blob: new Blob(['%PDF']) })

    await vi.waitFor(() => expect(replies).toHaveLength(1))
    expect(handlers.download).toHaveBeenCalledWith('plan.pdf', expect.any(Blob))
  })

  test('gives a surface the shared fonts it asks for', async () => {
    const { frame, handlers, replies } = opened()

    frame.postMessage({ t: 'font', id: 1, family: 'Carlito', weight: 400, style: 'normal', text: null })

    await vi.waitFor(() => expect(replies).toHaveLength(1))
    expect(replies).toContainEqual({ t: 'reply', id: 1, value: [{ unicodeRange: 'U+0000-00FF', bytes: new ArrayBuffer(3) }] })
    expect(handlers.font).toHaveBeenCalledWith(expect.objectContaining({ family: 'Carlito', weight: 400, style: 'normal' }))
  })

  test('answers a menu a surface asks for', async () => {
    const { frame, handlers, replies } = opened()

    frame.postMessage({ t: 'menu', id: 1, clicked: true, anchor: { x: 1, y: 2, width: 0, height: 0 }, keyboard: false, label: 'Appointment', entries: [{ id: 'edit', label: 'Edit' }] })

    await vi.waitFor(() => expect(replies).toContainEqual({ t: 'reply', id: 1, value: 'edit' }))
    expect(handlers.ask).toHaveBeenCalledWith(expect.objectContaining({ label: 'Appointment' }))
  })

  test('answers with the emoji a person picked', async () => {
    const { frame, handlers } = opened()

    frame.postMessage({ t: 'emoji', id: 1, clicked: true, anchor: { x: 1, y: 2, width: 0, height: 0 }, keyboard: false })

    await vi.waitFor(() => expect(handlers.ask).toHaveBeenCalledWith(expect.objectContaining({ t: 'emoji' })))
  })

  test('takes a dialog with sections, columns and tabs as the kit writes it', async () => {
    const { frame, handlers } = opened()
    const fields = { size: section('Size', { width: number('Width', { unit: 'mm', least: 1, most: 9, step: 0.5, value: null }) }), fill: colour('Fill', { none: 'No fill' }), font: text('Font', { suggestions: ['Inter'] }) }

    frame.postMessage({ t: 'dialog', id: 1, clicked: true, title: 'New', confirm: 'Save', columns: 2, fields, tabs: undefined, errors: undefined })
    frame.postMessage({ t: 'dialog', id: 2, clicked: true, title: 'New', confirm: 'Save', columns: undefined, fields: undefined, tabs: [{ title: 'Paper', fields }] })

    await vi.waitFor(() => expect(handlers.ask).toHaveBeenCalledTimes(2))
    expect(handlers.fail).not.toHaveBeenCalled()
  })

  const dialogOf = (fields: object) => ({ t: 'dialog', id: 1, clicked: true, title: 'New', confirm: 'Save', fields })

  test.each([
    ['a password that is already there', dialogOf({ secret: { kind: 'password', label: 'Password', value: 'rope' } })],
    ['a password the browser remembers', dialogOf({ secret: { kind: 'password', label: 'Password', remember: true } })],
    ['more fields than a dialog holds', dialogOf(Object.fromEntries(Array.from({ length: 25 }, (_, at) => [`f${at}`, { kind: 'text', label: 'x' }])))],
    ['fields and tabs at once', { ...dialogOf({}), tabs: [{ title: 'x', fields: {} }] }],
    ['a section within a section', dialogOf({ a: { kind: 'section', title: 'x', fields: { b: { kind: 'section', title: 'x', fields: {} } } } })],
    ['a menu without an end', { t: 'menu', id: 1, clicked: true, anchor: { x: 0, y: 0, width: 0, height: 0 }, keyboard: false, label: 'x', entries: Array.from({ length: 51 }, (_, at) => ({ id: `e${at}`, label: 'x' })) }],
  ])('closes a surface that asks for %s', async (_, message) => {
    const { frame, handlers } = opened()

    frame.postMessage(message)

    await vi.waitFor(() => expect(handlers.fail).toHaveBeenCalledOnce())
    expect(handlers.ask).not.toHaveBeenCalled()
  })

  test.each([
    ['the letters somebody writes', { t: 'writing', text: 'pier' }],
    ['an unknown message', { t: 'navigate', url: '/admin' }],
    ['words in place of whether it scrolled down', { t: 'scrolled', away: 'yes' }],
    ['a height that is no whole number', { t: 'height', height: 20.5 }],
    ['words in place of numbers for where it stands', { t: 'stood', stood: { '.0': ['pier', 0] } }],
    ['more data than a message may carry', { t: 'send', type: 'a', data: 'x'.repeat(300_000) }],
    ['a font weight no font has', { t: 'font', id: 1, family: 'Inter', weight: 1e9, style: 'normal', text: null }],
    ['a font text of no end', { t: 'font', id: 1, family: 'Inter', weight: 400, style: 'normal', text: 'x'.repeat(20_000) }],
    ['a value that is not json', { t: 'send', type: 'a', data: 10n }],
  ])('closes a surface that sends %s', async (_, message) => {
    const { frame, handlers } = opened()

    frame.postMessage(message)

    await vi.waitFor(() => expect(handlers.fail).toHaveBeenCalledOnce())
    expect(handlers.send).not.toHaveBeenCalled()
  })

  test('closes a surface that floods the page', async () => {
    const { frame, handlers } = opened()

    for (let index = 0; index <= MESSAGES_PER_SECOND; index += 1) frame.postMessage({ t: 'ready' })

    await vi.waitFor(() => expect(handlers.fail).toHaveBeenCalledWith('too many messages'))
  })

  test('holds a bounded number of messages until the surface is there', () => {
    const routes = createSurfaceRoutes()
    for (let index = 0; index < SURFACE_HELD_MESSAGES + 5; index += 1) routes.send(1, 'step', index, false)
    const deliver = vi.fn()

    routes.attach(1, deliver)

    expect(deliver).toHaveBeenCalledTimes(SURFACE_HELD_MESSAGES)
  })
})

describe('focus of a surface', () => {
  test('waits for the surface and is dropped with the view', () => {
    const routes = createSurfaceRoutes()
    const focus = vi.fn()

    routes.focus(7)
    routes.attach(7, vi.fn(), focus)
    expect(focus).toHaveBeenCalledTimes(1)
    routes.focus(7)
    expect(focus).toHaveBeenCalledTimes(2)
    routes.focus(8)
    routes.clear()
    routes.attach(8, vi.fn(), focus)
    expect(focus).toHaveBeenCalledTimes(2)
  })
})
