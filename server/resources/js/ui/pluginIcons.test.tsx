import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import { ICONS } from '@a-cloud/ui/marks'
import { Icon as Drawn } from '@a-cloud/ui/surface-react'
import { isDrawn } from './drawnIcons'
import { Icon } from './Icon'
import { PLUGIN_ICON_GLYPHS } from './pluginIcons'

const shape = (svg: string): string => svg.replace(/^\s*<svg[^>]*>|<\/svg>\s*$/g, '').replace(/\n\s*/g, '').replace(/><\/\w+>/g, '/>')

test('a surface draws every icon as the page does under the same name', () => {
  for (const name of ICONS) {
    const page = isDrawn(name) ? readFileSync(new URL(`./marks/${name}.svg`, import.meta.url), 'utf8') : renderToStaticMarkup(<Icon icon={PLUGIN_ICON_GLYPHS[name]} />)
    const surface = renderToStaticMarkup(<Drawn name={name} />)
    expect(shape(surface).replace(/><\/\w+>/g, '/>'), name).toBe(shape(page))
    for (const part of isDrawn(name) ? [] : ['stroke-width', 'stroke-linecap', 'stroke-linejoin', 'stroke', 'fill', 'viewBox']) expect(new RegExp(` ${part}="([^"]*)"`).exec(surface)?.[1], `${name} ${part}`).toBe(new RegExp(` ${part}="([^"]*)"`).exec(page)?.[1])
  }
})
