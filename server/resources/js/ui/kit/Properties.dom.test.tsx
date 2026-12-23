import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test } from 'vitest'
import { MultiSelectField } from './MultiSelectField'
import { Properties, Property } from './Properties'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test('a property keeps name and value in one line on a phone, and every value starts at the same place', async () => {
  const host = document.createElement('div')
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Properties label="Details">
        <Property label="Labels">
          <MultiSelectField label="Labels" hideLabel plain options={[]} value={[]} onChange={() => undefined} />
        </Property>
      </Properties>,
    ),
  )

  expect(host.querySelector('dl')?.className).not.toContain('grid-cols-1')
  expect(host.querySelector('button')?.className).toContain('in-data-[slot=property-value]:-ml-[9px]')
  await act(async () => root.unmount())
})
