import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import { PageHead } from './PageHead'

test('the title of a page is the heading of its content, without a surface, a line or a fixed place', () => {
  const html = renderToStaticMarkup(<PageHead title="Week 12" actions={<button>Go</button>} />)

  expect(html).toMatch(/<h1[^>]*text-xl[^>]*>Week 12<\/h1>/)
  expect(html).toContain('ml-auto')
  expect(html).not.toMatch(/border-|bg-|sticky|h-toolbar/)
})
