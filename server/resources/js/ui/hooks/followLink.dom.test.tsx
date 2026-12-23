import { describe, expect, test, vi } from 'vitest'

const visit = vi.hoisted(() => vi.fn())
const open = vi.hoisted(() => vi.fn())
vi.mock('@inertiajs/react', () => ({ router: { visit } }))
vi.mock('./openTab', () => ({ openInTab: open }))

describe('a link in a text', () => {
  test('to a page of this cloud opens here, and one to elsewhere in a new tab', async () => {
    const { followLink } = await import('./followLink')

    followLink('/apps/wiki/pages/3#who')
    followLink(`${location.pathname}#here`)
    followLink('https://example.org/')
    followLink('//example.org/')

    expect([visit.mock.calls, open.mock.calls]).toEqual([[['/apps/wiki/pages/3#who']], [['https://example.org/'], ['//example.org/']]])
  })
})
