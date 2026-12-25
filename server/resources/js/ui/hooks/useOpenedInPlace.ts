import { useState } from 'react'

export function useOpenedInPlace(open: boolean, drawn: object, isComplete: boolean): boolean {
  const [closed, setClosed] = useState<{ drawn: object; address: string } | null>(null)
  if (!open && isComplete && closed?.drawn !== drawn) setClosed({ drawn, address: location.href })
  return open && closed?.address === location.href
}
