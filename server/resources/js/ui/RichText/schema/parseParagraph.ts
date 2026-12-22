import type { Align } from '../model/wire'
import { LIST_STEP_PT } from './paragraphStyle'

const ALIGNS: readonly Align[] = ['left', 'center', 'right', 'justify']

function points(value: string): number | null {
  const pt = /^([\d.]+)pt$/.exec(value.trim())
  if (pt) return Number(pt[1])
  const px = /^([\d.]+)px$/.exec(value.trim())
  return px ? Math.round(Number(px[1]) * 0.75 * 10) / 10 : null
}

export function parsedParagraph(dom: HTMLElement): Record<string, unknown> {
  const align = ALIGNS.find((candidate) => candidate === dom.style.textAlign) ?? null
  const kind = dom.dataset.list === 'ordered' ? 'ordered' : dom.dataset.list === 'bullet' ? 'bullet' : null
  const level = Number(dom.dataset.level) || 0
  const left = points(dom.style.marginLeft)
  const list = kind ? { numId: null, level, kind, format: kind === 'ordered' ? 'decimal' : 'bullet', text: kind === 'ordered' ? '%1.' : '•' } : null
  const indent = !kind && left ? { left: Math.round(left / LIST_STEP_PT) * LIST_STEP_PT } : null
  return { align, list, indent }
}

export function parsedImage(dom: HTMLElement): Record<string, unknown> | false {
  const reference = dom.getAttribute('data-image')
  const src = reference ?? dom.getAttribute('src') ?? ''
  if (reference === null && !src.startsWith('data:image/')) return false
  const width = Number(dom.dataset.width) || (points(dom.style.width) ?? (Number(dom.getAttribute('width')) * 0.75 || 200))
  const height = Number(dom.dataset.height) || (points(dom.style.height) ?? (Number(dom.getAttribute('height')) * 0.75 || 150))
  return { src, alt: dom.getAttribute('alt'), width, height, wrap: dom.dataset.wrap ?? 'inline' }
}
