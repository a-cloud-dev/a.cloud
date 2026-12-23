import { afterEach, expect, test } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(() => cleanup())

const header: WireNode[] = [
  [2, 'AppHeader', { title: 'Inbox' }, [], [3, 4, 5]],
  [3, 'Text', {}, [], ['Unread']],
  [4, 'Spacer', {}, [], []],
  [5, 'IconButton', { icon: 'reply', label: 'Reply' }, ['press'], []],
]

test('actions stand at the right edge, behind everything the shell says itself', async () => {
  await draw(header)
  const drawn = document.querySelector('[data-slot="app-header"]')

  expect(drawn?.lastElementChild?.querySelector('[aria-label="Reply"]')).not.toBeNull()
  expect(drawn?.lastElementChild?.textContent).not.toContain('Unread')
  expect(drawn?.textContent?.indexOf('from Notes')).toBeLessThan(drawn?.textContent?.indexOf('Unread') ?? 0)
  expect(drawn?.querySelector('[aria-label="Reply"] svg')).not.toBeNull()
})
