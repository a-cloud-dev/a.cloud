import { afterEach, describe, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
})

const rows: WireNode[] = [
  [3, 'ListItem', { title: 'One', trailing: [{ kind: 'tag', label: 'Berth' }, { kind: 'text', text: '3' }] }, [], []],
  [4, 'ListItem', { title: 'Two', trailing: [{ kind: 'tag', label: 'A much longer epic' }, { kind: 'text', text: '' }] }, [], []],
]

const widths = async (aligned: boolean) => {
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return new DOMRect(0, 0, (this.textContent?.length ?? 0) * 8, 20)
  })
  const view = await draw([[2, 'List', { aligned }, [], [3, 4]], ...rows])
  return [...view.container.querySelectorAll('li [data-ends]')].map((ends) => [...ends.querySelectorAll<HTMLElement>(':scope > * > *')].map((mark) => mark.style.minWidth))
}

describe('the marks at the end of the rows of a list', () => {
  test('stand in columns as wide as the widest of each', async () => {
    expect(await widths(true)).toEqual([
      ['144px', '8px'],
      ['144px', '8px'],
    ])
  })

  test('keep their own width in any other list', async () => {
    expect(await widths(false)).toEqual([
      ['', ''],
      ['', ''],
    ])
  })
})
