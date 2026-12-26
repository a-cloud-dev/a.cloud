import { router } from '@inertiajs/react'
import { useWhileMounted } from './hooks/useWhileMounted'

export function useAfterHistoryStep(run: () => void): void {
  useWhileMounted(() => {
    let stop = () => {}
    const back = () => {
      stop()
      stop = router.on('navigate', () => {
        stop()
        run()
      })
    }
    window.addEventListener('popstate', back)
    return () => {
      stop()
      window.removeEventListener('popstate', back)
    }
  })
}
