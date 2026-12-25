import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, test } from 'vitest'
import type { InstallationView } from '@/types/api'
import { Installations, isPreparing } from './Installations'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const stops: (() => void)[] = []

afterEach(() => stops.splice(0).forEach((stop) => stop()))

async function shown(entry: InstallationView, about?: string) {
  const holder = document.body.appendChild(document.createElement('div'))
  const root = createRoot(holder)
  await act(async () => root.render(<Installations list={[entry]} about={about} />))
  stops.push(() => {
    act(() => root.unmount())
    holder.remove()
  })
  return holder
}

const notes = { id: 'notes', name: 'Notes', reason: null, needs: [] }

test('an app in preparation shows progress without a number', async () => {
  const holder = await shown({ ...notes, state: 'preparing' })
  const bar = holder.querySelector('[role="progressbar"]')

  expect(holder.textContent).toContain('Preparing Notes')
  expect(bar?.getAttribute('aria-valuenow')).toBeNull()
  expect(isPreparing([{ ...notes, state: 'preparing' }], 'notes')).toBe(true)
})

test('an installed app is said so', async () => {
  const holder = await shown({ ...notes, state: 'installed' })

  expect(holder.textContent).toContain('Notes is installed.')
  expect(holder.querySelector('[role="progressbar"]')).toBeNull()
})

test('an installed app that needs something names it with a way there', async () => {
  const holder = await shown({ ...notes, state: 'installed', needs: ['Heading', 'Place'] })

  expect(holder.textContent).toContain('Notes still needs: Heading, Place')
  expect(holder.querySelector('a')?.getAttribute('href')).toBe('/admin/apps/notes?tab=settings')
})

test('the page of the app names what it needs itself, so the message does not repeat it', async () => {
  const holder = await shown({ ...notes, state: 'installed', needs: ['Heading'] }, 'notes')

  expect(holder.textContent).toContain('Notes is installed.')
  expect(holder.textContent).not.toContain('still needs')
})

test('a refusal is an alert with its reason', async () => {
  const holder = await shown({ ...notes, state: 'refused', reason: 'the package is not the one the index names' })
  const alert = holder.querySelector('[role="alert"]')

  expect(alert?.textContent).toContain('Notes was not installed')
  expect(alert?.textContent).toContain('the package is not the one the index names')
})

test('changed wishes ask to confirm again', async () => {
  const holder = await shown({ ...notes, state: 'changed' })

  expect(holder.textContent).toContain('confirm again')
})
