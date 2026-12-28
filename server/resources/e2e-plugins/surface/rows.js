export default function rows(surface) {
  const list = document.createElement('div')
  list.style.cssText = 'height:100vh;overflow-y:auto;box-sizing:border-box;padding-bottom:var(--foot-room, 0px)'
  list.dataset.list = ''
  for (let at = 1; at <= 200; at += 1) {
    const row = document.createElement('div')
    row.textContent = `Message ${at}`
    row.style.height = '44px'
    list.append(row)
  }
  list.dataset.told = '0'
  for (const listen of [surface.onData, surface.onTheme, surface.onMessage, surface.onFocus]) listen(() => (list.dataset.told = String(Number(list.dataset.told) + 1)))
  document.body.style.margin = '0'
  document.body.append(list)
}
