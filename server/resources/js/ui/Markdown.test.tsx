import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Markdown } from './Markdown'

const render = (text: string) => renderToStaticMarkup(<Markdown text={text} from="" />)

describe('Markdown', () => {
  test('renders headings, emphasis and lists', () => {
    const html = render('# Title\n\nsome **bold** text\n\n- one\n- two')
    expect(html).toContain('<h1')
    expect(html).toContain('<strong>bold</strong>')
    expect(html.match(/<li>/g)).toHaveLength(2)
  })

  test('shows raw html as text instead of running it', () => {
    const html = render('<script>alert(1)</script><img src=x onerror=alert(1)>')
    expect(html).not.toContain('<script')
    expect(html).not.toContain('<img')
  })

  test('images are not loaded', () => {
    expect(render('![a cat](https://example.com/cat.png)')).not.toContain('<img')
  })
})
