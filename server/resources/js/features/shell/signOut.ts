import { router } from '@inertiajs/react'
import { inTime } from '@/remote/host/device/patience'
import type { Sentence } from '@/remote/host/device/sentences'
import { mayHoldStores } from '@/remote/host/device/traces'
import { DEVICE_ASK_MS } from '@/remote/limits'
import { createStore } from '@/store'
import type { ComponentType } from 'react'

type SignOutAsked = { Question: ComponentType<{ said: Sentence[] }>; said: Sentence[] }

export const signOutAsked = createStore<SignOutAsked | null>(null)

const ask = async (person: number): Promise<SignOutAsked | null> => {
  const { SignOutQuestion, sentencesOf } = await import('./SignOutQuestion')
  return { Question: SignOutQuestion, said: await sentencesOf(person) }
}

export const signOutNow = (): void => router.post('/logout')

export async function signOut(person: number): Promise<void> {
  const asked = mayHoldStores() ? await inTime(ask(person), DEVICE_ASK_MS, null) : null
  if (asked && asked.said.length > 0) signOutAsked.set(asked)
  else signOutNow()
}
