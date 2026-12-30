import { router } from '@inertiajs/react'
import { afterEach, expect, test, vi } from 'vitest'
import { confirmRefusedVisits } from './confirmVisits'
import { cancelConfirmation, finishConfirmation } from './confirmation'

const sent = { id: 'v1', url: new URL('https://cloud.test/admin/users'), method: 'post', data: { username: 'eve' }, completed: true }

const fire = (name: string, detail: object) => document.dispatchEvent(new CustomEvent(`inertia:${name}`, { detail }))

afterEach(() => {
  cancelConfirmation()
  vi.restoreAllMocks()
})

test('a visit that needs a confirmation is sent again with what was typed', () => {
  const visit = vi.spyOn(router, 'visit').mockImplementation(() => {})
  const stop = confirmRefusedVisits()

  fire('error', { errors: { confirmation: 'confirmation_required' }, visitId: 'v1' })
  fire('finish', { visit: sent })
  finishConfirmation()

  expect(visit).toHaveBeenCalledWith(sent.url, expect.objectContaining({ method: 'post', data: { username: 'eve' }, completed: undefined }))
  stop()
})

test('any other refused visit is left alone', () => {
  const visit = vi.spyOn(router, 'visit').mockImplementation(() => {})
  const stop = confirmRefusedVisits()

  fire('error', { errors: { username: 'already_exists' }, visitId: 'v1' })
  fire('finish', { visit: sent })
  finishConfirmation()

  expect(visit).not.toHaveBeenCalled()
  stop()
})
