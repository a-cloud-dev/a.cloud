import { later } from '@/ui/timers'

export const ANSWER_MS = 1000
export const SLOW_MS = 15_000

type Outcome = { signedOut: () => void; gone: () => void; fail: (reason: string) => void }

export function awaitAnswer(documentStatus: () => Promise<number>, { signedOut, gone, fail }: Outcome): () => void {
  let isOver = false
  const ask = async () => {
    const status = await documentStatus()
    if (isOver) return
    if (status === 401) return signedOut()
    if (status === 404) return gone()
    if (status !== 200) return fail(`the document of the surface answers ${status}`)
    cancel = later(() => fail('the surface does not answer'), SLOW_MS)
  }
  let cancel = later(() => void ask(), ANSWER_MS)
  return () => {
    isOver = true
    cancel()
  }
}
