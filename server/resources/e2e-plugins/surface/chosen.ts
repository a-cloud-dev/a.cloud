import '@a-cloud/ui/surface.css'
import { selectionBar, type DrawSurface, type SurfaceBar } from '@a-cloud/ui/surface'
import { styled } from './styled.ts'

const ALL = Array.from({ length: 40 }, (_, at) => String(at + 1))

const chosen: DrawSurface = async (surface) => {
  await styled(`${surface.assets}chosen.css`)
  const list = document.createElement('div')
  list.className = 'ac-scroll'
  list.style.cssText = 'height:300px;overflow-y:auto;padding:16px'
  const place = document.createElement('div')
  const done = document.createElement('output')
  document.body.append(list, done)
  list.append(place)
  const picked = new Set(['1', '2', '3'])
  const ticks = ALL.map((id) => {
    const row = document.createElement('label')
    const tick = document.createElement('input')
    row.className = 'ac-row'
    tick.className = 'ac-checkbox'
    tick.type = 'checkbox'
    tick.addEventListener('change', () => choose(tick.checked ? [...picked, id] : [...picked].filter((one) => one !== id)))
    row.append(tick, `Letter ${id}`)
    list.append(row)
    return { id, tick }
  })
  const now = (): SurfaceBar => ({
    count: picked.size,
    total: ALL.length,
    actions: [
      { id: 'archive', label: 'Archive', icon: 'archive' },
      { id: 'star', label: 'Star', icon: 'star', pressed: true },
      { id: 'label', label: 'Label', items: [{ id: 'harbour', label: 'Harbour' }, { id: 'ropes', label: 'Ropes' }] },
      { id: 'merge', label: 'Merge', disabled: true },
      { id: 'spam', label: 'Report spam', danger: true },
    ],
    more: [{ id: 'print', label: 'Print', icon: 'print' }, { id: 'delete', label: 'Delete', icon: 'trash', danger: true, separator: true }],
    onPress: (id) => (done.textContent = `${id} ${picked.size}`),
    onAll: () => choose(ALL),
    onClear: () => choose([]),
  })
  const bar = selectionBar(surface, place, now())
  function choose(ids: string[]) {
    picked.clear()
    for (const id of ids) picked.add(id)
    for (const { id, tick } of ticks) tick.checked = picked.has(id)
    bar.update(now())
  }
  choose([...picked])
}

export default chosen
