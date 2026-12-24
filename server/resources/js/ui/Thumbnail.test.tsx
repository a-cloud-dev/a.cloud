import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Thumbnail } from './Thumbnail'

describe('Thumbnail', () => {
  test('is a decorative, inset-bordered image that is dimmed in dark mode so white pages do not flash', () => {
    const html = renderToStaticMarkup(<Thumbnail src="/files/1/thumbnail" loading="lazy" />)
    expect(html).toContain('alt=""')
    expect(html).toContain('ring-border')
    expect(html).toContain('dark:brightness-80')
    expect(html).toContain('src="/files/1/thumbnail"')
  })

  test.each(['application/pdf', 'text/plain'])('shows the beginning of a page: %s', (mime) => {
    expect(renderToStaticMarkup(<Thumbnail src="/files/1/thumbnail" mime={mime} />)).toContain('object-top')
  })

  test.each(['image/jpeg', 'video/mp4', undefined])('keeps the middle of a picture: %s', (mime) => {
    expect(renderToStaticMarkup(<Thumbnail src="/files/1/thumbnail" mime={mime} />)).not.toContain('object-top')
  })
})
