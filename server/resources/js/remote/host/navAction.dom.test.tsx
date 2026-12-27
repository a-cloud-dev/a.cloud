import { act, useEffect } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test, vi } from 'vitest'
import type { WireNode } from '@a-cloud/ui/protocol'
import { useAppBar, type AppPrimary } from '@/ui/appBar'
import { cleanup, draw } from './testing.dom.tsx'

vi.mock('@inertiajs/react', async (importOriginal) => ({ ...(await importOriginal<object>()), Head: () => null }))

afterEach(cleanup)

const action = (sheet: string): WireNode => [2, 'NavAction', { label: 'New', items: [{ id: 'document', label: 'Document', icon: 'file' }, { id: 'sheet', label: sheet }] }, ['choose'], []]

test('a page that is drawn again tells the bar its main action once', async () => {
  const told: AppPrimary[] = []
  function Bar() {
    const { primary } = useAppBar()
    useEffect(() => {
      if (primary) told.push(primary)
    }, [primary])
    return null
  }
  const probe = createRoot(document.createElement('div'))
  act(() => probe.render(<Bar />))

  const { update } = await draw([action('Spreadsheet')])
  for (let round = 0; round < 20; round += 1) update(action('Spreadsheet'))
  expect(told).toHaveLength(1)
  update(action('Table'))

  expect(told).toHaveLength(2)
  expect(told[1]?.entries?.map((entry) => 'label' in entry && entry.label)).toEqual(['Document', 'Table'])
  act(() => probe.unmount())
})
