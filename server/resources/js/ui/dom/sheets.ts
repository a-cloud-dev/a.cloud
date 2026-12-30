import { later } from '../timers'

const DRAWN_AT_LATEST_MS = 3000

const apply = ({ sheet }: HTMLLinkElement) => {
  if (sheet?.media.mediaText === 'not all') sheet.media.mediaText = 'all'
}

const settled = (link: HTMLLinkElement) =>
  new Promise<void>((done) => {
    const end = () => {
      apply(link)
      done()
    }
    if (link.sheet || 'failed' in link.dataset) return end()
    for (const event of ['load', 'error']) link.addEventListener(event, end, { once: true })
  })

export function sheetsSettled(): Promise<unknown> {
  const links = [...document.querySelectorAll<HTMLLinkElement>('head link[rel=stylesheet]')]
  return Promise.race([Promise.all(links.map(settled)), new Promise<void>((done) => later(done, DRAWN_AT_LATEST_MS))])
}
