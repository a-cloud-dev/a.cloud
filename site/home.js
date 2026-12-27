const byId = (id) => document.getElementById(id)

const FIRST_SHOWN = 1
const COPIED_FOR_MS = 2000

const apps = [
  { id: 'files', name: 'Files', says: 'Files: folders, sharing, versions and trash.' },
  { id: 'calendar', name: 'Calendar', says: 'Calendar: drag, colour and share your week.' },
  { id: 'office', name: 'Office', says: 'Office: documents, spreadsheets and slides.' },
  { id: 'pdf', name: 'PDF', says: 'PDF: read, mark, sort pages and redact.' },
  { id: 'mail', name: 'Mail', says: 'Mail: your mailbox beside your files.' },
  { id: 'chat', name: 'Chat', says: 'Chat: teams, messages and calls.' },
  { id: 'projects', name: 'Projects', says: 'Projects: boards, backlog and planning.' },
  { id: 'wiki', name: 'Wiki', says: 'Wiki: what your team knows, with comments.' },
]

const icon = (id, size) => `<img src="icons/${id}.svg" alt="" width="${size}" height="${size}">`

const dock = document.querySelector('.dock')
dock.innerHTML = apps
  .map(({ id, name }) => `<button type="button" role="tab" id="tab-${id}" aria-controls="panel">${icon(id, 42)}${name}</button>`)
  .join('')
const tabs = [...dock.children]

function show(chosen) {
  const { id, name, says } = apps[chosen]
  tabs.forEach((tab, index) => {
    tab.setAttribute('aria-selected', String(index === chosen))
    tab.tabIndex = index === chosen ? 0 : -1
  })
  byId('shot').src = `shots/${id}.webp`
  byId('shot').alt = `The ${name} app`
  byId('say').textContent = says
  byId('panel').setAttribute('aria-labelledby', `tab-${id}`)
}

tabs.forEach((tab, index) => {
  tab.addEventListener('click', () => show(index))
  tab.addEventListener('pointerenter', () => {
    new Image().src = `shots/${apps[index].id}.webp`
  })
  tab.addEventListener('keydown', ({ key }) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[key]
    if (!step) return
    const next = (index + step + tabs.length) % tabs.length
    show(next)
    tabs[next].focus()
  })
})
show(FIRST_SHOWN)

byId('icons').innerHTML = [...apps.slice(1), { id: 'contacts', name: 'Contacts' }]
  .map(({ id, name }) => `<div>${icon(id, 52)}${name}</div>`)
  .join('')

byId('on').addEventListener('change', ({ target }) => {
  document.querySelector('.card').classList.toggle('off', !target.checked)
  byId('state').textContent = target.checked ? 'Active' : 'Off'
  byId('tell').textContent = target.checked
    ? 'Everything that is not on the list is refused. Try the switch.'
    : 'Calendar may do nothing now. Its events are kept for when you switch it on again.'
})

byId('copy').addEventListener('click', async () => {
  const says = (text) => {
    byId('copy').textContent = text
  }
  try {
    await navigator.clipboard.writeText(byId('cmd').textContent)
    says('Copied')
  } catch {
    says('Select the text')
  }
  setTimeout(() => says('Copy'), COPIED_FOR_MS)
})
