import { act } from 'react'
import { beforeEach, expect, test } from 'vitest'
import { answerErrors, answerWith, draw, field, press, startPage } from '@/test-page'
import { TextField } from './Fields'
import { FormDialog } from './FormDialog'
import { later } from './timers'

const settle = () => act(() => new Promise<void>((done) => void later(done, 20)))
const alerts = () => [...document.querySelectorAll('[role="alert"]')].map((one) => one.textContent)

beforeEach(startPage)

async function send(errors: Record<string, string>) {
  answerWith(() => answerErrors(errors))
  let closed = false
  await draw(
    <FormDialog title="New boat" submit="Launch" action="/boats" method="post" onClose={() => (closed = true)}>
      {(error) => <TextField name="name" label="Name" error={error('name')} />}
    </FormDialog>,
  )
  await press('Launch')
  await settle()
  return closed
}

test('an error without a field of its own is said above the buttons', async () => {
  expect(await send({ rudder: 'The rudder is missing.' })).toBe(false)

  expect(alerts()).toEqual(['The rudder is missing.'])
  expect(field('Name').getAttribute('aria-invalid')).toBeNull()
})

test('an error of a field is said there and nowhere else', async () => {
  expect(await send({ name: 'already_exists' })).toBe(false)

  expect(alerts()).toEqual(['That name is already taken'])
  expect(field('Name').getAttribute('aria-invalid')).toBe('true')
})

test('without errors the dialog closes', async () => {
  expect(await send({})).toBe(true)
})

test('the request to confirm is left to its dialog, not said in the form', async () => {
  expect(await send({ confirmation: 'confirmation_required' })).toBe(false)

  expect(alerts()).toEqual([])
})
