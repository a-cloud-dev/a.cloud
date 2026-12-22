import { describe, expect, test } from 'vitest'
import type { MailRef } from '@/types/api'
import { saveInTurn, type Drafts } from './compose'

const ref = (uid: number): MailRef => ({ mailboxId: 1, uid })

describe('saving drafts in turn', () => {
  test('a later save waits for the one before and replaces its draft', async () => {
    const drafts: Drafts = { last: null, queue: Promise.resolve() }
    const seen: (number | null)[] = []
    const save = (uid: number) => (last: MailRef | null) => {
      seen.push(last?.uid ?? null)
      return Promise.resolve(ref(uid))
    }
    expect(await Promise.all([saveInTurn(drafts, save(1)), saveInTurn(drafts, save(2))])).toEqual([true, true])
    expect(seen).toEqual([null, 1])
    expect(drafts.last).toEqual(ref(2))
  })

  test('a failed save says so, keeps the last draft and does not block the next one', async () => {
    const drafts: Drafts = { last: ref(7), queue: Promise.resolve() }
    expect(await saveInTurn(drafts, () => Promise.reject(new Error('offline')))).toBe(false)
    expect(drafts.last).toEqual(ref(7))
    expect(await saveInTurn(drafts, () => Promise.resolve(ref(8)))).toBe(true)
  })
})
