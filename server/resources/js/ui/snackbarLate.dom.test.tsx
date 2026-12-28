import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, test } from 'vitest'
import { notify } from './dom/snackbar'
import { SnackbarHost } from './Snackbar'
import { later } from './timers'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

test('a message said before the part that shows it is there is shown once it is', async () => {
  const root = createRoot(document.body.appendChild(document.createElement('div')))
  act(() => {
    root.render(<SnackbarHost />)
    notify('Harbour saved')
  })
  expect(document.querySelector('[data-sonner-toast]')).toBeNull()

  await act(async () => void (await import('./shadcn/sonner')))
  await act(() => new Promise<void>((done) => later(done, 100)))
  expect(document.querySelector('[data-sonner-toast]')?.textContent).toContain('Harbour saved')
  act(() => root.unmount())
})
