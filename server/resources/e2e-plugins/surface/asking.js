const ENTRIES = [
  { id: 'edit', label: 'Edit' },
  { id: 'today', label: 'Today', checked: true },
  { id: 'remove', label: 'Delete', danger: true },
]

const FIELDS = {
  title: { kind: 'text', label: 'Title', required: true, maxLength: 40 },
  allDay: { kind: 'checkbox', label: 'All day' },
  day: { kind: 'date', label: 'Day' },
  guests: { kind: 'number', label: 'Guests' },
  colour: { kind: 'select', label: 'Colour', options: [{ value: 'green', label: 'Green' }, { value: 'red', label: 'Red' }] },
}

export default function asking(surface) {
  const output = document.createElement('output')
  const say = (value) => (output.textContent = JSON.stringify(value))
  const failed = (failure) => say(String(failure.message ?? failure))
  const menu = (at) => surface.menu(ENTRIES, { at, label: 'Appointment' })
  const dialog = () => surface.dialog({ title: 'New appointment', confirm: 'Save', fields: FIELDS })
  const button = (name, act) => {
    const made = document.createElement('button')
    made.textContent = name
    made.addEventListener('click', (event) => void act(event).then(say, failed))
    document.body.append(made)
  }
  button('Menu', (event) => menu(event))
  button('Far away', () => menu({ x: -500, y: 9000 }))
  button('Twice', async (event) => Promise.all([menu(event), menu(event)]))
  button('Dialog', () => dialog())
  button('Then', async (event) => ((await menu(event)) === 'edit' ? dialog() : null))
  button('Rename', async (event) => {
    const picked = await menu(event)
    const field = document.createElement('input')
    field.setAttribute('aria-label', 'Name')
    document.body.append(field)
    field.focus()
    return picked
  })
  button('Later', async (event) => {
    await new Promise((resolve) => setTimeout(resolve, 1500))
    return menu(event.target)
  })
  const board = document.createElement('div')
  board.textContent = 'Board'
  board.style.cssText = 'height:200px'
  board.addEventListener('contextmenu', (event) => {
    event.preventDefault()
    void menu(event).then(say, failed)
  })
  document.body.append(board, output)
  menu({ x: 1, y: 1 }).then(say, failed)
}
