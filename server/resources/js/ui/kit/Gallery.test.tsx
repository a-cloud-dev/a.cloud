import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { Gallery } from './Gallery'
import { InputSuggestions } from './InputSuggestions'

describe('Gallery', () => {
  const items = [{ id: 'a', label: 'Alpha', preview: <i /> }, { id: 'b', label: 'Beta', preview: <i /> }]

  test('marks only the selected option', () => {
    const html = renderToStaticMarkup(<Gallery items={items} selected="b" onPick={() => undefined} />)
    expect(html.match(/aria-selected="true"/g)).toHaveLength(1)
    expect(html).toContain('role="listbox"')
    expect(html).toContain('repeat(4, 1fr)')
  })

  test('honours the column count', () => {
    expect(renderToStaticMarkup(<Gallery items={items} columns={3} onPick={() => undefined} />)).toContain('repeat(3, 1fr)')
  })
})

describe('InputSuggestions', () => {
  test('renders nothing without an anchor', () => {
    expect(renderToStaticMarkup(<InputSuggestions anchor={null} label="x" options={[{ id: 'a', label: 'A' }]} active={0} id="s" onPick={() => undefined} />)).toBe('')
  })
})
