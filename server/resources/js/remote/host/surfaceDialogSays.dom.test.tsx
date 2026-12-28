import { act } from 'react'
import { beforeEach, expect, test, vi } from 'vitest'
import { draw, startPage } from '@/test-page'
import { SurfaceDialog } from './surfaceDialog.tsx'

beforeEach(startPage)

test('the dialog of a surface that only says something has one button, Close, and answers null, with Enter too', async () => {
  const answer = vi.fn<(value: unknown) => void>()
  await draw(<SurfaceDialog asked={{ t: 'dialog', id: 1, clicked: true, title: 'Word count', fields: { words: { kind: 'fact', label: 'Words', value: '1,204' } } }} app="Easel" answer={answer} />)
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('[role="dialog"] button')]
  expect(buttons.map((one) => one.textContent)).toEqual(['Close'])
  expect(document.activeElement).toBe(buttons[0])

  await act(async () => document.querySelector('form')?.requestSubmit())

  expect(answer).toHaveBeenCalledExactlyOnceWith(null)
})
