import { useEffect, useState } from 'react'
import { useMediaQuery } from '../hooks/useMediaQuery'

export function useFolded(): [boolean, () => void] {
  const low = useMediaQuery('(max-height: 480px)')
  const [chosen, choose] = useState<boolean | null>(null)
  const folded = chosen ?? low
  useEffect(() => {
    const fold = (event: KeyboardEvent) => {
      if (event.key !== 'F1' || !event.ctrlKey) return
      event.preventDefault()
      choose((before) => !(before ?? matchMedia('(max-height: 480px)').matches))
    }
    addEventListener('keydown', fold)
    return () => removeEventListener('keydown', fold)
  }, [])
  return [folded, () => choose(!folded)]
}
