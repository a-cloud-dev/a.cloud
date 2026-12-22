import { isActiveHref } from '@/href'
import { ownData } from './ownData'
import type { References } from './references'
import { safeSlice } from './sliceData'
import { dataImageAllowed, filterStyle, msoList } from './styleFilter'

const DROP = new Set(['SCRIPT', 'STYLE', 'META', 'LINK', 'IFRAME', 'OBJECT', 'EMBED', 'FORM', 'INPUT', 'BUTTON', 'SELECT', 'TEXTAREA', 'SVG', 'MATH', 'CANVAS', 'VIDEO', 'AUDIO', 'TITLE', 'HEAD', 'NOSCRIPT', 'TEMPLATE'])
const KEEP = new Set(['P', 'DIV', 'SPAN', 'BR', 'B', 'STRONG', 'I', 'EM', 'U', 'S', 'STRIKE', 'DEL', 'SUB', 'SUP', 'A', 'IMG', 'H1', 'H2', 'H3', 'H4', 'H5', 'H6', 'TABLE', 'THEAD', 'TBODY', 'TFOOT', 'TR', 'TD', 'TH', 'UL', 'OL', 'LI', 'MARK', 'BLOCKQUOTE', 'PRE', 'CODE'])
const KEEP_ATTRIBUTES: Record<string, readonly string[]> = { A: ['href', 'title'], IMG: ['src', 'alt'], TD: ['colspan', 'rowspan'], TH: ['colspan', 'rowspan'], OL: ['type'] }

const MAX_PASTED_IMAGE_BYTES = 10 * 1024 * 1024

function cleanAttributes(element: HTMLElement, known: References): void {
  const allowed = KEEP_ATTRIBUTES[element.tagName] ?? []
  const slice = safeSlice(element.getAttribute('data-pm-slice') ?? '')
  const own = ownData(element, known)
  const style = filterStyle(element.getAttribute('style') ?? '')
  const list = element.dataset.list
  const level = element.dataset.level
  for (const name of element.getAttributeNames()) if (!allowed.includes(name)) element.removeAttribute(name)
  if (style) element.setAttribute('style', style)
  if (slice) element.setAttribute('data-pm-slice', slice)
  for (const [name, value] of own) element.setAttribute(name, value)
  if (list === 'bullet' || list === 'ordered') element.setAttribute('data-list', list)
  if (level && /^\d$/.test(level)) element.setAttribute('data-level', level)
  const href = element.getAttribute('href')
  if (href !== null && !isActiveHref(href)) element.removeAttribute('href')
  if (element.tagName !== 'IMG') return
  if (element.hasAttribute('data-image')) element.removeAttribute('src')
  else if (!dataImageAllowed(element.getAttribute('src') ?? '', MAX_PASTED_IMAGE_BYTES)) element.remove()
}

function listParagraph(owner: Document, source: HTMLElement, kind: 'bullet' | 'ordered', level: number): HTMLElement {
  const paragraph = owner.createElement('p')
  paragraph.dataset.list = kind
  paragraph.dataset.level = String(Math.min(8, Math.max(0, level)))
  for (const child of [...source.childNodes]) {
    if (child instanceof HTMLElement && (child.tagName === 'UL' || child.tagName === 'OL')) continue
    paragraph.append(child)
  }
  return paragraph
}

function flattenList(owner: Document, list: HTMLElement, level: number, out: HTMLElement[]): void {
  const kind = list.tagName === 'OL' ? 'ordered' : 'bullet'
  for (const item of list.children) {
    if (!(item instanceof HTMLElement) || item.tagName !== 'LI') continue
    out.push(listParagraph(owner, item, kind, level))
    for (const nested of item.children) if (nested instanceof HTMLElement && (nested.tagName === 'UL' || nested.tagName === 'OL')) flattenList(owner, nested, level + 1, out)
  }
}

function convertWordLists(owner: Document, body: HTMLElement): void {
  for (const paragraph of [...body.children]) {
    if (!(paragraph instanceof HTMLElement)) continue
    const list = msoList(paragraph.getAttribute('style') ?? '')
    if (!list) continue
    for (const ignored of [...paragraph.children]) if (ignored instanceof HTMLElement && /mso-list:\s*ignore/i.test(ignored.getAttribute('style') ?? '')) ignored.remove()
    const ordered = paragraph.classList.contains('MsoListParagraph') && /^\s*\d/.test(paragraph.textContent ?? '')
    paragraph.dataset.list = ordered ? 'ordered' : 'bullet'
    paragraph.dataset.level = String(Math.min(8, list.level - 1))
  }
  void owner
}

function walk(owner: Document, node: Node, known: References): void {
  for (const child of [...node.childNodes]) {
    if (child.nodeType === Node.COMMENT_NODE) {
      child.remove()
      continue
    }
    if (!(child instanceof HTMLElement)) continue
    if (DROP.has(child.tagName.toUpperCase()) || child.tagName.includes(':')) {
      child.remove()
      continue
    }
    if (child.tagName === 'UL' || child.tagName === 'OL') {
      const flat: HTMLElement[] = []
      flattenList(owner, child, 0, flat)
      child.replaceWith(...flat)
      for (const paragraph of flat) walk(owner, paragraph, known)
      continue
    }
    walk(owner, child, known)
    if (!KEEP.has(child.tagName)) {
      child.replaceWith(...child.childNodes)
      continue
    }
    cleanAttributes(child, known)
  }
}

export function sanitizePastedHtml(html: string, known: References): string {
  const owner = new DOMParser().parseFromString(html, 'text/html')
  convertWordLists(owner, owner.body)
  walk(owner, owner.body, known)
  for (const bold of [...owner.body.children]) {
    if (bold instanceof HTMLElement && bold.tagName === 'B' && /font-weight:\s*normal/i.test(bold.getAttribute('style') ?? '')) bold.replaceWith(...bold.childNodes)
  }
  return owner.body.innerHTML
}
