import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test } from 'vitest'
import { MultiSelectField } from './MultiSelectField'

const options = [{ id: 'a', label: 'Alpha' }, { id: 'b', label: 'Beta' }]

describe('MultiSelectField', () => {
  test('shows the selected labels and submits their ids under the name', () => {
    const html = renderToStaticMarkup(<MultiSelectField label="Tags" name="tags" options={options} value={['b', 'a']} onToggle={() => undefined} />)
    expect(html).toContain('Tags')
    expect(html).toContain('Alpha')
    expect(html).toContain('Beta')
    expect(html).toContain('name="tags" value="b,a"')
  })

  test('disabled disables the trigger', () => {
    expect(renderToStaticMarkup(<MultiSelectField label="Tags" options={options} value={[]} onToggle={() => undefined} disabled />)).toContain('disabled=""')
  })
})
