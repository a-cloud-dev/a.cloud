import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Gallery, type GalleryLabels } from './Gallery'
import { reachOf } from './hooks/useScrollReach'

const LABELS: GalleryLabels = { list: 'Screenshots', title: 'Screenshot', close: 'Close', previous: 'Earlier', next: 'More', open: (position) => `Open ${position}` }

const picture = (name: string) => ({ src: `/${name}.png`, alt: name })

describe('Gallery', () => {
  test('arrows are offered only towards where there is more to see', () => {
    expect(reachOf(0, 300, 300)).toEqual({ back: false, forward: false })
    expect(reachOf(0, 300, 900)).toEqual({ back: false, forward: true })
    expect(reachOf(300, 300, 900)).toEqual({ back: true, forward: true })
    expect(reachOf(600, 300, 900)).toEqual({ back: true, forward: false })
  })

  test('one picture fills the width and has no arrows', () => {
    const html = renderToStaticMarkup(<Gallery pictures={[picture('one')]} labels={LABELS} />)
    expect(html).toContain('w-full')
    expect(html).not.toContain('max-w-[85%]')
    expect(html).not.toContain('More')
  })

  test('every picture can be opened by name', () => {
    const html = renderToStaticMarkup(<Gallery pictures={[picture('one'), picture('two')]} labels={LABELS} />)
    expect(html).toContain('aria-label="Open 1"')
    expect(html).toContain('aria-label="Open 2"')
    expect(html).toContain('snap-x')
  })
})
