import { catalog } from './catalog.js'

const MOST_HITS = 12
const WORDS_BEFORE = 50
const WEIGHTS = { p: 9, h: 8, x: 1 }

let index
let chosen = 0

const plain = (text) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')

const withPlain = (entry) => ({ ...entry, seen: { p: plain(entry.p), h: plain(entry.h), x: plain(entry.x) } })

async function load(base) {
  const answer = await fetch(`${base}search.json`)
  if (!answer.ok) throw new Error(String(answer.status))
  const entries = await answer.json()
  return entries.map(withPlain)
}

function renewed(entries, { apps }) {
  const now = apps.map(({ name, url, summary }) => withPlain({ k: 'apps', p: name, h: '', u: url, x: summary }))
  return [...now, ...entries.filter(({ k }) => k !== 'apps')]
}

function score({ k, h, seen }, words) {
  let total = 0
  for (const word of words) {
    let best = 0
    for (const [field, weight] of Object.entries(WEIGHTS)) {
      const at = seen[field].indexOf(word)
      if (at < 0) continue
      const isStart = at === 0 || !/[\p{L}\p{N}]/u.test(seen[field][at - 1])
      best = Math.max(best, weight * (isStart ? 2 : 1) * (seen[field] === word ? 2 : 1))
    }
    if (best === 0) return 0
    total += best
  }
  const isWholePage = h === '' ? 2 : 0
  return total + isWholePage + ({ apps: 4, inside: -5 }[k] ?? 0)
}

export function find(entries, typed) {
  const words = plain(typed).split(/\s+/).filter(Boolean)
  if (words.length === 0) return []
  const rated = entries.map((entry) => ({ entry, points: score(entry, words) }))
  const hits = rated.filter(({ points }) => points > 0).sort((a, b) => b.points - a.points)
  return hits.slice(0, MOST_HITS).map(({ entry }) => ({ entry, words }))
}

function marked(text, words) {
  const low = plain(text)
  const places = low.length === text.length ? words.map((word) => [low.indexOf(word), word.length]).filter(([at]) => at >= 0) : []
  const first = places.sort((a, b) => a[0] - b[0])[0]
  if (!first) return [text]
  const [at, length] = first
  const from = at > WORDS_BEFORE ? text.indexOf(' ', at - WORDS_BEFORE) + 1 : 0
  const mark = document.createElement('mark')
  mark.textContent = text.slice(at, at + length)
  return [(from > 0 ? '… ' : '') + text.slice(from, at), mark, text.slice(at + length)]
}

function row({ entry, words }, position, parts) {
  const item = document.createElement('li')
  item.role = 'option'
  item.id = `hit-${position}`
  const link = document.createElement('a')
  link.href = entry.u
  link.tabIndex = -1
  const title = document.createElement('b')
  title.append(...marked(entry.h || entry.p, words))
  const place = document.createElement('small')
  place.textContent = entry.h ? `${parts[entry.k]} · ${entry.p}` : parts[entry.k]
  const text = document.createElement('span')
  text.append(...marked(entry.x, words))
  link.append(title, place, text)
  item.append(link)
  return item
}

export async function open(dialog, base) {
  if (dialog.open) return
  const input = dialog.querySelector('input')
  const list = dialog.querySelector('ul')
  const status = dialog.querySelector('[role=status]')
  const parts = JSON.parse(dialog.dataset.parts)
  const choose = (next) => {
    const items = [...list.children]
    chosen = items.length === 0 ? 0 : (next + items.length) % items.length
    items.forEach((item, at) => item.setAttribute('aria-selected', String(at === chosen)))
    input.setAttribute('aria-activedescendant', items[chosen]?.id ?? '')
    items[chosen]?.scrollIntoView({ block: 'nearest' })
  }
  const show = () => {
    if (!index) return
    const hits = find(index, input.value)
    list.replaceChildren(...hits.map((hit, at) => row(hit, at, parts)))
    status.textContent = input.value.trim() !== '' && hits.length === 0 ? dialog.dataset.none : ''
    choose(0)
  }
  input.oninput = show
  input.onkeydown = (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
    if (step) {
      event.preventDefault()
      choose(chosen + step)
    } else if (event.key === 'Enter') {
      event.preventDefault()
      const link = list.children[chosen]?.querySelector('a')
      if (!link) return
      dialog.close()
      location.assign(link.href)
    }
  }
  list.onclick = () => dialog.close()
  dialog.onclick = (event) => event.target === dialog && dialog.close()
  dialog.showModal()
  input.select()
  try {
    index ??= await load(base)
    show()
  } catch {
    status.textContent = dialog.dataset.failed
    return
  }
  const now = await catalog(base)
  if (!now) return
  index = renewed(index, now)
  if (input.value.trim() !== '') show()
}
