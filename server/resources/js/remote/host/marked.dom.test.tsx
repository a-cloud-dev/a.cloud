import { afterEach, expect, test } from 'vitest'
import { cleanup, draw } from './testing.dom.tsx'

afterEach(cleanup)

test('a row sets off the words of a search in its title and description', async () => {
  const { container } = await draw([[2, 'ListItem', { title: 'Berth plan', description: 'Where the ferry takes its berth', marked: ['berth'] }, [], []]])

  expect([...container.querySelectorAll('mark')].map((mark) => mark.textContent)).toEqual(['Berth', 'berth'])
  expect(container.textContent).toContain('Where the ferry takes its berth')
})
