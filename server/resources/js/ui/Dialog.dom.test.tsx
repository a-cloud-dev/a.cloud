import { act, useState } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, test } from 'vitest'
import { Dialog } from './Dialog'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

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

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 10)))

function Controlled({ removeTrigger }: { removeTrigger: boolean }) {
  const [open, setOpen] = useState(false)
  const [used, setUsed] = useState(false)
  return (
    <main tabIndex={-1}>
      {removeTrigger && used ? null : (
        <button
          type="button"
          id="trigger"
          onClick={() => {
            setOpen(true)
          }}
        >
          Open
        </button>
      )}
      <Dialog open={open} onClose={() => setOpen(false)} title="Question">
        <button type="button" id="inside" onClick={() => setUsed(true)}>
          Use
        </button>
        <button type="button" id="done" onClick={() => setOpen(false)}>
          Done
        </button>
      </Dialog>
    </main>
  )
}

const find = (id: string) => document.getElementById(id)

async function press(id: string): Promise<void> {
  await act(async () => {
    find(id)?.focus()
    find(id)?.click()
  })
  await settle()
}

async function openAndClose(removeTrigger: boolean): Promise<void> {
  await act(async () => root.render(<Controlled removeTrigger={removeTrigger} />))
  await press('trigger')
  expect(document.querySelector('[role=dialog]')?.contains(document.activeElement)).toBe(true)
  await press('inside')
  await press('done')
  expect(document.querySelector('[role=dialog]')).toBeNull()
}

function Asking() {
  const [open, setOpen] = useState(false)
  return (
    <main tabIndex={-1}>
      <button type="button" id="trigger" onClick={() => setOpen(true)}>
        Open
      </button>
      <Dialog open={open} onClose={() => setOpen(false)} title="Name">
        <input autoFocus id="name" />
        <button type="button" id="done" onClick={() => setOpen(false)}>
          Done
        </button>
      </Dialog>
    </main>
  )
}

describe('Dialog without a trigger of its own', () => {
  test('returns focus to what opened it', async () => {
    await openAndClose(false)
    expect(document.activeElement).toBe(find('trigger'))
  })

  test('returns focus to the main area when what opened it is gone', async () => {
    await openAndClose(true)
    expect(find('trigger')).toBeNull()
    expect(document.activeElement).toBe(document.querySelector('main'))
  })

  test('does so again on every opening', async () => {
    await openAndClose(false)
    await press('trigger')
    await press('done')
    expect(document.activeElement).toBe(find('trigger'))
  })

  test('returns focus after a field that takes it by itself, every time', async () => {
    await act(async () => root.render(<Asking />))
    for (const _ of [1, 2]) {
      await press('trigger')
      expect(document.activeElement).toBe(find('name'))
      await press('done')
      expect(document.activeElement).toBe(find('trigger'))
    }
  })
})
