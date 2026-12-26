import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Gallery } from './Gallery'
import { reachOf } from './hooks/useScrollReach'

const picture = (name: string) => ({ src: `/${name}.png`, alt: name })

describe('Gallery', () => {
  test('arrows are offered only towards where there is more to see', () => {
    expect(reachOf(0, 300, 300)).toEqual({ back: false, forward: false })
    expect(reachOf(0, 300, 900)).toEqual({ back: false, forward: true })
    expect(reachOf(300, 300, 900)).toEqual({ back: true, forward: true })
    expect(reachOf(600, 300, 900)).toEqual({ back: true, forward: false })
  })

  test('one picture fills the width and has no arrows', () => {
    const html = renderToStaticMarkup(<Gallery pictures={[picture('one')]} label="Screenshots of Mail" />)
    expect(html).toContain('w-full')
    expect(html).not.toContain('max-w-[85%]')
    expect(html).not.toContain('Next picture')
  })

  test('every picture can be opened by name', () => {
    const html = renderToStaticMarkup(<Gallery pictures={[picture('one'), picture('two')]} label="Screenshots of Mail" />)
    expect(html).toContain('aria-label="Open picture 1 of 2"')
    expect(html).toContain('aria-label="Open picture 2 of 2"')
    expect(html).toContain('snap-x')
  })
})
