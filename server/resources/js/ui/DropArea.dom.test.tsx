import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, test } from 'vitest'
import { DropArea } from './DropArea'
import type { Uploaded } from './useFieldUploads'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

const texts = { failed: 'Upload failed', refused: 'Not taken here', remove: (name: string) => `Remove ${name}` }

async function area(accept?: string) {
  const dropped: Uploaded[][] = []
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  const upload = async (file: File) => {
    if (file.name === 'broken.png') throw new Error('no')
    return `id-${file.name}`
  }
  await act(async () => root.render(<DropArea label="Attach" accept={accept} texts={texts} upload={upload} onDrop={(files) => void dropped.push(files)} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  const drag = (type: string, files: File[] = []) =>
    act(async () => {
      const event = new Event(type, { bubbles: true, cancelable: true })
      Object.assign(event, { dataTransfer: { types: ['Files'], files } })
      document.body.dispatchEvent(event)
    })
  return { holder, dropped, drag }
}

const file = (name: string, type = 'image/png') => new File(['x'], name, { type })

describe('files dropped on a page', () => {
  test('say what dropping does while they hover', async () => {
    const { holder, drag } = await area()
    await drag('dragenter')
    expect(holder.querySelector('[data-slot="drop-overlay"]')?.textContent).toBe('Attach')
    await drag('dragleave')
    expect(holder.querySelector('[data-slot="drop-overlay"]')).toBeNull()
  })

  test('are uploaded and handed on together', async () => {
    const { holder, dropped, drag } = await area()
    await drag('drop', [file('a.png'), file('b.png')])

    expect(dropped).toEqual([[{ id: 'id-a.png', name: 'a.png', size: 1 }, { id: 'id-b.png', name: 'b.png', size: 1 }]])
    expect(holder.querySelectorAll('[data-slot="upload-row"]')).toHaveLength(0)
  })

  test('that fail or are not taken stay listed with the reason', async () => {
    const { holder, dropped, drag } = await area('image/*')
    await drag('drop', [file('broken.png'), file('notes.txt', 'text/plain')])

    expect(dropped).toEqual([])
    expect([...holder.querySelectorAll('[role="alert"]')].map((each) => each.textContent)).toEqual(['Upload failed', 'Not taken here'])
  })
})
