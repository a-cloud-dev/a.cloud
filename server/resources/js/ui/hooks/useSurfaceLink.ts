import { useEffect, useEffectEvent } from 'react'

export function useSurfaceLink(data: unknown, names: string, sendData: () => void, sendNames: () => void, stop: () => void): void {
  const dataChanged = useEffectEvent(sendData)
  const namesChanged = useEffectEvent(sendNames)
  const gone = useEffectEvent(stop)
  useEffect(() => dataChanged(), [data])
  useEffect(() => namesChanged(), [names])
  useEffect(() => () => gone(), [])
}
