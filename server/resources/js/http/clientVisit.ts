import { router } from '@inertiajs/react'

const here = () => window.location.href

export function changeUrl(url: string, how: 'push' | 'replace'): void {
  const before = here()
  const dropped = () => here() === before && new URL(url, before).href !== before
  const sayAgainAfterTheAnswerThatCrossed = () => {
    if (!dropped()) return
    const stop = router.on('finish', ({ detail }) => {
      if (detail.visit.prefetch) return
      stop()
      if (dropped()) changeUrl(url, how)
    })
  }
  router[how]({ url, preserveScroll: true, preserveState: true, onFinish: sayAgainAfterTheAnswerThatCrossed })
}
