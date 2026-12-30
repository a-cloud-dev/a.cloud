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

  test('with the whole address of this cloud, however it is written, is a page of this cloud', async () => {
    const { followLink } = await import('./followLink')
    const { fromOf } = await import('./crossing')
    visit.mockClear()
    open.mockClear()

    const { origin, host } = location
    for (const start of [origin, `https://${host}`, `//${host}`, origin.toUpperCase(), '']) {
      followLink(`${start}/apps/mail/?compose=new&title=My offer`)
      followLink(`${start}/apps/%6dail?compose=new`)
      followLink(`${start}/x/../apps/mail/9?compose=new`)
    }

    expect(open).not.toHaveBeenCalled()
    expect(visit).toHaveBeenCalledTimes(15)
    for (const [address] of visit.mock.calls) {
      const { pathname, search } = new URL(String(address), origin)
      expect(fromOf(`${pathname}${search}`)).toBe('')
    }
    followLink(`${origin}/s/abc`)
    expect(open.mock.calls).toEqual([[`${origin}/s/abc`]])
  })
})
