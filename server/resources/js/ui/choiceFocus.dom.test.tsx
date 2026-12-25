import { act, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import { PlusIcon } from 'lucide-react'
import { CommandPalette } from './CommandPalette'
import { SelectField } from './Fields'
import { later } from './timers'
import { Select } from './kit/Select'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true, ResizeObserver: class { observe() {} unobserve() {} disconnect() {} } })
vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => undefined, removeEventListener: () => undefined }))

let end = () => {}
afterEach(() => end())

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))

async function show(view: ReactNode) {
  const container = document.body.appendChild(document.createElement('div'))
  const root = createRoot(container)
  end = () => {
    act(() => root.unmount())
    container.remove()
  }
  await act(async () => root.render(view))
  return container
}

const press = async (target: HTMLElement | null, key: string) => {
  await act(async () => {
    target?.focus()
    target?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }))
  })
  await settle()
}

const options = [
  { value: 'low', label: 'Low' },
  { value: 'high', label: 'High' },
]

test.each([
  ['a field', <SelectField key="field" label="Tide">{options.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</SelectField>],
  ['a compact choice', <Select key="compact" label="Tide" value="low" options={options} onChange={() => undefined} />],
])('%s gives the keyboard back to itself once a value is chosen', async (_, view) => {
  const container = await show(view)
  const button = container.querySelector('button')
  await press(button, 'Enter')
  const [first] = document.querySelectorAll<HTMLElement>('[role="menuitem"]')
  await press(first ?? null, 'Enter')

  expect(document.querySelector('[role="menu"]')).toBeNull()
  expect(document.activeElement).toBe(button)
})

function Commands() {
  const [open, setOpen] = useState(false)
  return (
    <main tabIndex={-1}>
      <button onClick={() => setOpen(true)}>Add a field</button>
      {open ? (
        <CommandPalette open onOpenChange={setOpen} title="Fields" placeholder="Find a field" empty="None" query="" onQueryChange={() => undefined} groups={[{ id: 'all', heading: 'All', items: [{ id: 'depth', label: 'Depth', icon: PlusIcon, onSelect: () => undefined }] }]} />
      ) : null}
    </main>
  )
}

test('the window of commands says its name and gives the keyboard back to where it was opened', async () => {
  const container = await show(<Commands />)
  const button = container.querySelector('button')
  await act(async () => {
    button?.focus()
    button?.click()
  })
  await settle()
  const field = document.querySelector<HTMLInputElement>('[role="dialog"] input')
  expect(field?.labels?.[0]?.textContent).toBe('Fields')

  await press(field, 'Enter')

  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(document.activeElement).toBe(button)
})
