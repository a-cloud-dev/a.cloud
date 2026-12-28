type Politeness = 'assertive' | 'polite'

let host: HTMLElement | null = null

let calm: HTMLElement | null = null

function stack(): HTMLElement {
  if (host?.isConnected) return host
  host = document.createElement('div')
  host.dataset.slot = 'notices'
  host.setAttribute('aria-live', 'assertive')
  host.className = 'pointer-events-none fixed right-3 bottom-36 left-3 z-40 flex flex-col items-end gap-2 md:top-3 md:bottom-auto md:left-auto md:w-90'
  calm = document.createElement('div')
  calm.setAttribute('aria-live', 'polite')
  calm.className = 'flex w-full flex-col items-end gap-2 empty:hidden'
  host.append(calm)
  document.body.append(host)
  return host
}

export function noticeHost(politeness: Politeness = 'assertive'): HTMLElement {
  const shared = stack()
  return politeness === 'polite' && calm ? calm : shared
}
