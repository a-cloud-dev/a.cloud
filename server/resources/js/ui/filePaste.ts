import { useEffect, useEffectEvent, type RefObject } from 'react'

type Taker = { place: Element; whole: boolean; take: (files: File[]) => void }

const WINDOW = '[role="dialog"], [role="alertdialog"]'
const ASKING = '[data-slot="dialog-content"][data-state="open"]'
const WORDS = 'input, textarea, [contenteditable="true"]'

const takers: Taker[] = []

export function pastedFiles({ clipboardData, target }: Pick<ClipboardEvent, 'clipboardData' | 'target'>): File[] {
  const files = [...(clipboardData?.files ?? [])]
  const words = clipboardData?.getData('text/plain').trim() ?? ''
  const isNamed = words === files.map((file) => file.name).join('\n')
  const isWritten = target instanceof Element && target.closest(WORDS) !== null
  return isWritten && words !== '' && !isNamed ? [] : files
}

function fit({ place, whole }: Taker, at: Element): number {
  if (place.contains(at)) return 3
  if (at.closest('form')?.contains(place)) return 2
  return whole ? 1 : 0
}

function takerFor(at: Element): Taker | undefined {
  const around = at.closest(WINDOW) ?? [...document.querySelectorAll(ASKING)].at(-1) ?? null
  const near = takers.filter(({ place }) => place.closest(WINDOW) === around)
  const best = Math.max(...near.map((taker) => fit(taker, at)))
  const found = near.filter((taker) => fit(taker, at) === best)
  return found.at(-1)?.whole ? found.at(-1) : found[0]
}

function paste(event: ClipboardEvent): void {
  if (event.defaultPrevented) return
  const files = pastedFiles(event)
  const taker = files.length > 0 ? takerFor(event.target instanceof Element ? event.target : document.body) : undefined
  if (!taker) return
  event.preventDefault()
  taker.take(files)
}

export function useFilePaste(place: RefObject<Element | null>, enabled: boolean, onFiles: (files: File[]) => void, whole = false): void {
  const take = useEffectEvent(onFiles)
  useEffect(() => {
    if (!enabled || !place.current) return
    const taker: Taker = { place: place.current, whole, take: (files) => take(files) }
    if (takers.length === 0) window.addEventListener('paste', paste)
    takers.push(taker)
    return () => {
      takers.splice(takers.indexOf(taker), 1)
      if (takers.length === 0) window.removeEventListener('paste', paste)
    }
  }, [place, enabled, whole])
}
