import { useEffect, useEffectEvent, useState } from 'react'

const carriesFiles = (event: DragEvent): boolean => event.dataTransfer?.types.includes('Files') === true

const areas: symbol[] = []

export function usePageDrop(enabled: boolean, take: (files: File[]) => void): boolean {
  const [over, setOver] = useState(false)
  const drop = useEffectEvent(take)
  useEffect(() => {
    if (!enabled) return
    const area = Symbol('area')
    areas.push(area)
    let depth = 0
    const mine = (event: DragEvent) => areas.at(-1) === area && carriesFiles(event)
    const show = (next: number) => {
      depth = Math.max(0, next)
      setOver(depth > 0)
    }
    const enter = (event: DragEvent) => {
      if (mine(event)) show(depth + 1)
    }
    const hover = (event: DragEvent) => {
      if (!mine(event) || event.defaultPrevented) return
      event.preventDefault()
      if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy'
    }
    const leave = (event: DragEvent) => {
      if (mine(event)) show(depth - 1)
    }
    const release = (event: DragEvent) => {
      if (!mine(event)) return
      show(0)
      if (event.defaultPrevented) return
      event.preventDefault()
      drop([...(event.dataTransfer?.files ?? [])])
    }
    const listeners = [['dragenter', enter], ['dragover', hover], ['dragleave', leave], ['drop', release]] as const
    listeners.forEach(([name, listener]) => window.addEventListener(name, listener))
    return () => {
      listeners.forEach(([name, listener]) => window.removeEventListener(name, listener))
      areas.splice(areas.indexOf(area), 1)
      setOver(false)
    }
  }, [enabled])
  return over
}
