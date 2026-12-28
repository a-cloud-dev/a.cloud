export default function rows() {
  const list = document.createElement('div')
  list.style.cssText = 'height:100vh;overflow-y:auto'
  list.dataset.list = ''
  for (let at = 1; at <= 200; at += 1) {
    const row = document.createElement('div')
    row.textContent = `Message ${at}`
    row.style.height = '44px'
    list.append(row)
  }
  document.body.style.margin = '0'
  document.body.append(list)
}
