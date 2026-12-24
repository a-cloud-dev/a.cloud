import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Page } from './Page'

describe('Page', () => {
  test('has a title heading and actions, and never caps its width', () => {
    const html = renderToStaticMarkup(
      <Page title="Account" lead="Your details" actions={<button>Save</button>}>
        <p>Body</p>
      </Page>,
    )
    expect(html).toContain('<h1')
    expect(html).toContain('Your details')
    expect(html).toContain('Save')
    expect(html).not.toMatch(/max-w-(?!full)/)
  })
})
