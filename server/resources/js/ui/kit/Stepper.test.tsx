import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Stepper } from './Stepper'

describe('Stepper', () => {
  test('shows the value between a decrease and an increase button', () => {
    const html = renderToStaticMarkup(<Stepper label="Size" value={12} onChange={() => undefined} />)
    expect(html).toContain('value="12"')
    expect(html).toContain('aria-label="Size: less"')
    expect(html).toContain('aria-label="Size: more"')
  })

  test('the buttons stop at the limits', () => {
    const html = renderToStaticMarkup(<Stepper label="Size" value={1} min={1} max={1} onChange={() => undefined} />)
    expect(html.match(/disabled=""/g)).toHaveLength(2)
  })
})
