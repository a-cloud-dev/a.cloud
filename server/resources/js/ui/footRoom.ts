import { createSignal } from '@/store'

const GAP = 8
const ROUND = '[data-slot="round-action"]'

const round = createSignal()

export const roundChanged = round.tell

function covered(frame: Element): number {
  const button = document.querySelector<HTMLElement>(ROUND)
  const around = button?.offsetParent
  if (!button || !around) return 0
  const { bottom, height } = frame.getBoundingClientRect()
  const top = around.getBoundingClientRect().top + button.offsetTop
  return Math.min(Math.max(0, Math.ceil(bottom - top + GAP)), Math.floor(height / 2))
}

export function watchFootRoom(frame: Element, tell: (px: number) => void): () => void {
  let told: number | null = null
  const look = () => {
    const px = covered(frame)
    if (px === told) return
    told = px
    tell(px)
  }
  const sizes = new ResizeObserver(look)
  sizes.observe(frame)
  const leave = round.subscribe(look)
  look()
  return () => {
    sizes.disconnect()
    leave()
  }
}
