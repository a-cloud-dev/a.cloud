import { FolderPlusIcon } from 'lucide-react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test } from 'vitest'
import { useContributeNewEntries } from '@/ui/newEntries'
import type { MenuEntry } from '@/ui/Menu'
import { useAppPrimary } from '@/ui/appBar'
import { CreateMenu, RoundCreate, SideCreate } from './CreateMenu'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const ENTRIES: MenuEntry[] = [{ id: 'folder', label: 'New folder', icon: FolderPlusIcon, onSelect: () => undefined }]

function Contributor() {
  useContributeNewEntries('files', ENTRIES)
  return null
}

let root: Root

beforeEach(() => {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

test('the header offers no New button while nothing can be created', async () => {
  await act(async () => root.render(<CreateMenu />))
  expect(document.querySelector('button')).toBeNull()
})

test('the header New button appears with the entries an app contributes', async () => {
  await act(async () =>
    root.render(
      <>
        <Contributor />
        <CreateMenu />
      </>,
    ),
  )
  expect(document.querySelector('button')?.textContent).toContain('New')
})

test('where the bar is short of room New keeps its sign and its name', async () => {
  await act(async () =>
    root.render(
      <>
        <Contributor />
        <CreateMenu short />
      </>,
    ),
  )
  const button = document.querySelector('button')
  expect(button?.textContent).toBe('')
  expect(button?.getAttribute('aria-label')).toBe('New')
})

const KINDS: MenuEntry[] = [{ id: 'document', label: 'Document', onSelect: () => undefined }]

function Offering() {
  useAppPrimary({ label: 'Create', icon: FolderPlusIcon, entries: KINDS })
  return null
}

test.each([
  ['side bar', <SideCreate key="side" />],
  ['narrow side bar', <SideCreate key="strip" strip />],
  ['corner of a phone', <RoundCreate key="round" />],
])('an app that makes several kinds of things opens them from one button: %s', async (_, button) => {
  await act(async () =>
    root.render(
      <>
        <Offering />
        {button}
      </>,
    ),
  )
  const buttons = document.querySelectorAll('button')
  expect(buttons).toHaveLength(1)
  expect(buttons[0]?.getAttribute('aria-label') ?? buttons[0]?.textContent).toBe('Create')

  await act(async () => buttons[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })))

  expect([...document.querySelectorAll('[role="menuitem"]')].map((item) => item.textContent)).toEqual(['Document'])
})

test('the sign of the narrow side bar stands in the middle of its button', async () => {
  await act(async () =>
    root.render(
      <>
        <Contributor />
        <SideCreate strip />
      </>,
    ),
  )
  const look = document.querySelector('button')?.className.split(' ') ?? []
  expect(look).toContain('justify-center')
  expect(look).not.toContain('justify-start')
})
