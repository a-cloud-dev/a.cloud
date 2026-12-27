import { useEffect, type RefObject } from 'react'

export function useSeenArea(ref: RefObject<HTMLElement | null>, wanted: boolean): void {
  useEffect(() => {
    const seen = window.visualViewport
    const element = ref.current
    if (!wanted || !seen || !element) return
    const fit = () => {
      const covered = seen.scale === 1 && seen.height < window.innerHeight
      element.style.top = covered ? `${seen.offsetTop}px` : ''
      element.style.height = covered ? `${seen.height}px` : ''
    }
    fit()
    seen.addEventListener('resize', fit)
    seen.addEventListener('scroll', fit)
    return () => {
      seen.removeEventListener('resize', fit)
      seen.removeEventListener('scroll', fit)
      element.style.top = ''
      element.style.height = ''
    }
  }, [ref, wanted])
}
