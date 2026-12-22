import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { ProgressBar } from './ProgressBar'

describe('ProgressBar', () => {
  test('is a labelled progressbar that shows a share from 0 to 1 as percent', () => {
    const html = renderToStaticMarkup(<ProgressBar tone="meter" value={0.424} label="Storage" />)
    expect(html).toContain('role="progressbar"')
    expect(html).toContain('aria-label="Storage"')
    expect(html).toContain('aria-valuemin="0"')
    expect(html).toContain('aria-valuemax="100"')
    expect(html).toContain('aria-valuenow="42"')
  })

  test('the bar width is the share in percent', () => {
    expect(renderToStaticMarkup(<ProgressBar tone="meter" value={0.75} label="Storage" />)).toContain('width:75%')
  })
})
