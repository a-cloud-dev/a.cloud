import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (original) => ({ ...(await original<typeof import('@inertiajs/react')>()), Head: () => null }))

afterEach(cleanup)

const one = (type: string, props: object, events: string[] = []): WireNode => [2, type, { ...props }, events, []]

describe('a text field of an app', () => {
  test.each([['change'], ['commit']])('shows its placeholder when it listens to %s', async (event) => {
    const { container } = await draw([one('TextField', { label: 'Query', value: '', placeholder: 'status = open' }, [event])])

    expect(container.querySelector('input')?.placeholder).toBe('status = open')
  })

  test('shows it on several lines too', async () => {
    const { container } = await draw([one('TextField', { label: 'Notes', value: '', multiline: true, placeholder: 'What happened?' }, ['change'])])

    expect(container.querySelector('textarea')?.placeholder).toBe('What happened?')
  })
})

describe('the fields that take the line', () => {
  test('a field of several choices is as wide as the others while nothing is chosen', async () => {
    const { container } = await draw([one('MultiSelectField', { label: 'Labels', values: [], options: [{ value: 'a', label: 'A' }] }, ['change'])])

    expect(container.querySelector('button')?.parentElement?.className).toContain('w-full')
  })

  test('a search field takes the line when the app asks for it', async () => {
    const narrow = await draw([one('SearchField', { label: 'Search', value: '' }, ['change'])])
    const short = narrow.container.querySelector('input')?.closest('.w-60')
    cleanup()
    const { container } = await draw([one('SearchField', { label: 'Search', value: '', wide: true }, ['change'])])

    expect([short === null, container.querySelector('input')?.closest('.w-60') ?? null]).toEqual([false, null])
  })
})

describe('days in a column', () => {
  const card = (count: number): WireNode => one('ListItem', { title: 'Ropes', trailing: [{ kind: 'dots', count, label: `${count} days in this column` }] })

  test('are one dot each, named for everyone', async () => {
    await draw([card(4)])
    const dots = document.querySelector('[role="img"][aria-label="4 days in this column"]')

    expect(dots?.children.length).toBe(4)
  })

  test('are ten dots at most', async () => {
    await draw([card(40)])

    expect(document.querySelector('[role="img"][aria-label="40 days in this column"]')?.children.length).toBe(10)
  })
})
