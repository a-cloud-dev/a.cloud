import { FolderPlusIcon } from 'lucide-react'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, test } from 'vitest'
import { useContributeNewEntries } from '@/ui/newEntries'
import type { MenuEntry } from '@/ui/Menu'
import { CreateMenu } from './CreateMenu'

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
