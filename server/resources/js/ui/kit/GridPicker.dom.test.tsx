import { act } from 'react'
import { expect, test } from 'vitest'
import { control, draw } from '@/test-page'
import { GridPicker } from './GridPicker'

const key = (name: string) => act(async () => document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })))

test('the arrow keys move by one cell and by one row, and stop at the edge', async () => {
  await draw(<GridPicker rows={3} columns={4} caption={(row, column) => `${row} x ${column}`} onPick={() => undefined} />)
  await act(async () => control('1 x 1').focus())
  const reached: (string | null | undefined)[] = []
  for (const name of ['ArrowUp', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowDown', 'ArrowDown']) {
    await key(name)
    reached.push(document.activeElement?.getAttribute('aria-label'))
  }
  expect(reached).toEqual(['1 x 1', '1 x 2', '2 x 2', '2 x 1', '3 x 1', '3 x 1'])
})
