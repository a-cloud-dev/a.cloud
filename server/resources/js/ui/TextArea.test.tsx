import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { TextArea, type TextAreaProps } from './TextArea'

const texts = { toolbar: 'Formatting', bold: 'Bold', italic: 'Italic', link: 'Link', list: 'List', quote: 'Quote', image: 'Insert picture', linkPrompt: 'Address', linkSave: 'Insert', linkCancel: 'Cancel', linkText: 'text', boldText: 'bold', italicText: 'emphasis' }

const render = (props: Partial<TextAreaProps>) => renderToStaticMarkup(<TextArea label="Message" value="Hello" onChange={() => undefined} texts={texts} {...props} />)

describe('TextArea', () => {
  test('only the wanted formats are offered', () => {
    const html = render({ formats: ['bold', 'list'] })
    expect(html).toContain('aria-label="Bold"')
    expect(html).toContain('aria-label="List"')
    expect(html).not.toContain('aria-label="Italic"')
    expect(html).not.toContain('type="file"')
    expect(render({})).not.toContain('role="toolbar"')
  })

  test('no more pictures can be inserted than allowed', () => {
    expect(render({ formats: ['image'], images: 2, imageLimit: 2 })).toMatch(/<button[^>]*disabled=""[^>]*aria-label="Insert picture"|<button[^>]*aria-label="Insert picture"[^>]*disabled=""/)
    expect(render({ formats: ['image'], images: 1, imageLimit: 2 })).not.toMatch(/disabled=""/)
  })
})
