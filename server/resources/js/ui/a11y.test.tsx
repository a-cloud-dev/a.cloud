import { EllipsisIcon } from 'lucide-react'
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Avatar } from './Avatar'
import { IconButton } from './Button'
import { SelectField } from './Fields'
import { ToolbarButton } from './kit/ToolbarButton'
import { Menu } from './Menu'

const tagWith = (html: string, attribute: string) => html.match(new RegExp(`<[a-z]+[^>]*${attribute}[^>]*>`, 'g')) ?? []

describe('menu triggers', () => {
  test('the button itself carries the popup state, no wrapper does', () => {
    const html = renderToStaticMarkup(<Menu trigger={<IconButton icon={EllipsisIcon} label="More" tip={false} />} entries={[]} />)
    expect(tagWith(html, 'aria-expanded')).toHaveLength(1)
    expect(tagWith(html, 'aria-expanded')[0]).toMatch(/^<button.*aria-label="More"/)
    expect(html).not.toContain('<span data-slot="menu-trigger"')
  })
})

describe('SelectField', () => {
  test('is named by its label and the value it shows', () => {
    const html = renderToStaticMarkup(
      <SelectField label="Kind" value="idea">
        <option value="task">Task</option>
        <option value="idea">Idea</option>
      </SelectField>,
    )
    const [button = ''] = tagWith(html, 'aria-expanded')
    const [label, value] = (/aria-labelledby="([^"]+)"/.exec(button)?.[1] ?? '').split(' ')
    expect(button).not.toContain('aria-label=')
    expect(button).toContain('aria-haspopup="menu"')
    expect(html).toMatch(new RegExp(`id="${label}"[^>]*>Kind<`))
    expect(html).toMatch(new RegExp(`id="${value}"[^>]*>Idea<`))
  })
})

describe('names contain the visible text', () => {
  test('a toolbar button that shows a value says it', () => {
    const named = (label: string, text: string) => renderToStaticMarkup(<ToolbarButton label={label} text={text} tooltip={false} />)
    expect(named('Font size', '11')).toContain('aria-label="Font size: 11"')
    expect(named('Heading 1', 'Heading 1')).toContain('aria-label="Heading 1"')
  })

  test('initials of an avatar are a picture, not text', () => {
    const html = renderToStaticMarkup(<Avatar name="Anna Weber" />)
    expect(html).toContain('data-initials="AW"')
    expect(html).not.toContain('>AW<')
  })
})
