import { useEffect } from 'react'

export function useFocusRequest(holder: { current: HTMLElement | null }, request: string | null, done: () => void) {
  useEffect(() => {
    if (request === null) return
    const target = [...(holder.current?.querySelectorAll<HTMLElement>('[data-focus]') ?? [])].find((each) => each.dataset.focus === request)
    if (!target) return
    target.focus()
    target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    done()
  })
}
