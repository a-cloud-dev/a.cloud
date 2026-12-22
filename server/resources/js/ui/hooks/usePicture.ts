import { useEffect, useEffectEvent, useState } from 'react'
import { openPicture, type Picture } from '../crop/picture'

export function usePicture(source: Blob | null, onFailed: () => void): Picture | null {
  const [picture, setPicture] = useState<Picture | null>(null)
  const failed = useEffectEvent(onFailed)
  useEffect(() => {
    if (!source) return undefined
    let current = true
    openPicture(source).then(
      (opened) => (current ? setPicture(opened) : undefined),
      () => (current ? failed() : undefined),
    )
    return () => {
      current = false
    }
  }, [source])
  return picture?.source === source ? picture : null
}
