const COPIED_FOR_MS = 2000
const root = document.documentElement
const { base, copy, copied, copyFailed } = document.body.dataset

function addCopyButton(figure) {
  const button = document.createElement('button')
  button.type = 'button'
  button.className = 'copy'
  button.textContent = copy
  button.addEventListener('click', async () => {
    const text = figure.querySelector('code').textContent
    button.textContent = await navigator.clipboard.writeText(text).then(() => copied, () => copyFailed)
    setTimeout(() => (button.textContent = copy), COPIED_FOR_MS)
  })
  figure.append(button)
}

function switchTheme() {
  const isDark = getComputedStyle(root).colorScheme === 'dark' || (!root.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches)
  root.dataset.theme = isDark ? 'light' : 'dark'
  localStorage.setItem('theme', root.dataset.theme)
}

async function openSearch() {
  const { open } = await import(`${base}assets/search.js`)
  open(document.querySelector('dialog.search'), base)
}

function followContents() {
  const links = [...document.querySelectorAll('.contents a')]
  if (links.length === 0) return
  const headings = links.map((link) => document.getElementById(link.hash.slice(1)))
  const mark = () => {
    const passed = headings.filter((heading) => heading.getBoundingClientRect().top < innerHeight / 4).length
    links.forEach((link, index) => link.toggleAttribute('aria-current', index === Math.max(passed - 1, 0)))
  }
  new IntersectionObserver(mark, { rootMargin: '0px 0px -75% 0px', threshold: [0, 1] }).observe(headings[0])
  const seen = new IntersectionObserver(mark, { rootMargin: '0px 0px -75% 0px', threshold: [0, 1] })
  headings.forEach((heading) => seen.observe(heading))
}

function turnPicture(event) {
  const button = event.target.closest('.shot .back, .shot .on')
  if (!button) return
  event.preventDefault()
  const next = document.getElementById(button.getAttribute('popovertarget'))
  button.closest('.shot').hidePopover()
  next.showPopover()
  ;(next.querySelector(`.${button.className}`) ?? next.querySelector('.shut')).focus()
}

function turnByKey(event) {
  const side = { ArrowLeft: '.back', ArrowRight: '.on' }[event.key]
  if (side) event.target.closest('.shot')?.querySelector(side)?.click()
}

document.addEventListener('click', turnPicture)
document.addEventListener('keydown', turnByKey)
document.querySelectorAll('figure.code').forEach(addCopyButton)
document.querySelector('[data-theme-switch]').addEventListener('click', switchTheme)
document.querySelectorAll('[data-search]').forEach((button) => button.addEventListener('click', openSearch))
document.addEventListener('keydown', (event) => {
  const isTyping = event.target.closest('input, textarea, select')
  const isAsked = (event.key === '/' && !isTyping) || (event.key === 'k' && (event.metaKey || event.ctrlKey))
  if (!isAsked) return
  event.preventDefault()
  openSearch()
})
followContents()
const side = document.querySelector('.side')
const here = side?.querySelector('ul:not(.parts) [aria-current=page]')
if (here) side.scrollTop += here.getBoundingClientRect().top - side.getBoundingClientRect().top - side.clientHeight / 2
