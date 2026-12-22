import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { ChipInput } from './ChipInput'
import { chipQuery, withChip } from './chipInput/tokens'

const none = () => undefined

describe('ChipInput', () => {
  test('only the text after the last separator is looked up', () => {
    expect(chipQuery('Anna <anna@example.test>, bo')).toBe('bo')
    expect(chipQuery('anna@example.test; bob')).toBe('bob')
    expect(chipQuery('anna@example.test, ')).toBe('')
  })

  test('a picked suggestion replaces what was typed and leaves room for the next one', () => {
    expect(withChip('bo', 'Bob <bob@example.test>')).toBe('Bob <bob@example.test>, ')
    expect(withChip('anna@example.test, bo', 'bob@example.test')).toBe('anna@example.test, bob@example.test, ')
  })

  test('suggestions stay closed until something is typed and the action sits in the row', () => {
    const html = renderToStaticMarkup(<ChipInput label="To" value="anna" onChange={none} onQuery={none} suggestions={[{ id: '1', label: 'Anna', insert: 'anna' }]} suggestionsLabel="Suggested" action={{ label: 'Cc and Bcc', onSelect: none }} />)
    expect(html).toContain('aria-label="To"')
    expect(html).toContain('Cc and Bcc')
    expect(html).not.toContain('role="listbox"')
  })
})
