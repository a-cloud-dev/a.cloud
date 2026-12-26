import { createSignal } from '@/store'

const UNAUTHORIZED = 401
const signedOut = createSignal()

export const onSignedOut = signedOut.subscribe

export function noticeSignOut(status: number): void {
  if (status === UNAUTHORIZED) signedOut.tell()
}
