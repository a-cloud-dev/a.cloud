const place = (name, tag = 'div') => {
  const element = document.createElement(tag)
  element.setAttribute('aria-label', name)
  element.style.cssText = 'min-height:3rem;margin:8px;padding:8px;border:1px solid var(--border)'
  document.body.append(element)
  return element
}

export default function sheet() {
  const cells = place('Cells')
  cells.setAttribute('role', 'grid')
  cells.tabIndex = 0
  cells.addEventListener('keydown', (event) => {
    if (event.key.length !== 1 || event.ctrlKey || event.metaKey) return
    event.preventDefault()
    event.stopImmediatePropagation()
    cells.textContent += event.key
  })
  const own = place('Own')
  own.setAttribute('role', 'textbox')
  own.contentEditable = 'true'
  own.addEventListener('keydown', (event) => event.stopPropagation())
  own.addEventListener('beforeinput', (event) => {
    event.preventDefault()
    own.textContent += event.data ?? ''
  })
  const button = place('Press', 'button')
  button.textContent = 'Press'
}
