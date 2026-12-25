import { describe, expect, test } from 'vitest'
import { refusalOf } from './refusal'

describe('why an app was not installed', () => {
  test('is said in plain words for what was refused, with the words of the server as details', () => {
    expect(refusalOf({ plugin: 'migrations: column "a" is missing' })).toEqual({ message: 'store.refused.package', details: 'plugin: migrations: column "a" is missing' })
    expect(refusalOf({ migrations: 'too large' })?.message).toBe('store.refused.data')
    expect(refusalOf({ generation: 'cannot be prepared' })?.message).toBe('store.refused.server')
    expect(refusalOf({ capability: 'not declared' })?.message).toBe('store.refused.rights')
    expect(refusalOf({ revision: 'conflict' })?.message).toBe('store.refused.changed')
    expect(refusalOf({ name: 'invalid' })).toEqual({ message: 'store.refused.unknown', details: 'name: invalid' })
  })

  test('names the app that needs an update, by the kind of the refusal and not by its words', () => {
    expect(refusalOf({ generation: 'cannot be prepared', needsUpdate: 'wiki' })).toEqual({ message: 'store.refused.outdated', app: 'wiki', details: 'generation: cannot be prepared' })
    expect(refusalOf({ generation: 'cannot be prepared: signature differs from the platform' })?.message).toBe('store.refused.server')
  })

  test('is nothing while nothing was refused', () => {
    expect(refusalOf({})).toBeNull()
  })
})
