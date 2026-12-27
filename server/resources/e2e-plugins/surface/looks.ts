import '@a-cloud/ui/surface.css'
import { icon, type DrawSurface, type IconName } from '@a-cloud/ui/surface'

const styled = (address: string) =>
  new Promise((done) => {
    const link = document.createElement('link')
    link.rel = 'stylesheet'
    link.href = address
    link.onload = done
    document.head.append(link)
  })

function drawn<Name extends keyof HTMLElementTagNameMap>(name: Name, className: string, text = ''): HTMLElementTagNameMap[Name] {
  const made = document.createElement(name)
  made.className = className
  made.textContent = text
  return made
}

const button = (looks: string, text: string) => drawn('button', `ac-button ${looks}`, text)

function disabled(made: HTMLButtonElement) {
  made.disabled = true
  return made
}

function pictured(name: IconName, label: string, pressed?: boolean) {
  const made = drawn('button', 'ac-icon-button')
  made.setAttribute('aria-label', label)
  if (pressed) made.setAttribute('aria-pressed', 'true')
  made.append(icon(name))
  return made
}

function tick(label: string, checked: boolean) {
  const made = drawn('input', 'ac-checkbox')
  made.type = 'checkbox'
  made.checked = checked
  made.setAttribute('aria-label', label)
  return made
}

function line(...held: HTMLElement[]) {
  const made = drawn('p', '')
  made.style.cssText = 'display:flex;align-items:center;gap:12px;margin:0 0 12px'
  made.append(...held)
  return made
}

const looks: DrawSurface = async (surface) => {
  await styled(`${surface.assets}looks.css`)
  const tinted = drawn('span', 'ac-chip ac-tinted', 'Tinted')
  tinted.style.setProperty('--tone', 'var(--signal-green)')
  const field = drawn('input', 'ac-field')
  field.value = 'Written'
  field.setAttribute('aria-label', 'Field')
  const chosen = drawn('button', 'ac-row', 'Chosen row')
  chosen.setAttribute('aria-current', 'true')
  document.body.append(
    line(button('', 'Outlined'), button('ac-filled', 'Filled'), button('ac-text', 'Text'), button('ac-quiet', 'Quiet'), button('ac-danger', 'Danger'), disabled(button('', 'Off')), disabled(button('ac-filled', 'Filled off')), pictured('star', 'Star'), pictured('pin', 'Pinned', true)),
    line(drawn('span', 'ac-chip', 'Tag'), tinted, tick('Checked', true), tick('Empty', false)),
    line(field),
    drawn('button', 'ac-row', 'First row'),
    chosen,
  )
}

export default looks
