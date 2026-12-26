import { describe, expect, test } from 'vitest'
import { appsReducer, initialApps } from './appsState'

const token = { token: { id: 1, name: 'Laptop', createdAt: 1, lastUsedAt: null, lastIp: null, app: null }, secret: 'abc' }

describe('appsReducer', () => {
  test('submitting needs a name and blocks double submits', () => {
    expect(appsReducer(initialApps, { type: 'submit' })).toBe(initialApps)
    const typed = appsReducer(initialApps, { type: 'name', value: 'Laptop' })
    const sending = appsReducer(typed, { type: 'submit' })
    expect(sending.creating).toBe(true)
    expect(appsReducer(sending, { type: 'submit' })).toBe(sending)
  })

  test('created shows the secret once and clears the form', () => {
    const sending = appsReducer(appsReducer(initialApps, { type: 'name', value: 'Laptop' }), { type: 'submit' })
    const done = appsReducer(sending, { type: 'created', token })
    expect(done).toMatchObject({ name: '', creating: false, created: token })
    expect(appsReducer(done, { type: 'dismiss' }).created).toBeNull()
  })

  test('the chosen app stays for the next password', () => {
    const chosen = appsReducer(initialApps, { type: 'app', value: 'mail' })
    expect(chosen.app).toBe('mail')
    expect(appsReducer(chosen, { type: 'created', token }).app).toBe('mail')
  })

  test('failure keeps the name and shows the message', () => {
    const typed = appsReducer(initialApps, { type: 'name', value: 'Laptop' })
    const failed = appsReducer(appsReducer(typed, { type: 'submit' }), { type: 'failed', message: 'no' })
    expect(failed).toMatchObject({ name: 'Laptop', creating: false, error: 'no' })
  })
})
