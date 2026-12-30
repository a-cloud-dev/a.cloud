const ENTRIES = [
  { id: 'edit', label: 'Edit', keys: 'e' },
  { id: 'today', label: 'Today', checked: true },
  { id: 'link', label: 'Copy link', copy: '/letters/7' },
  { id: 'letter', label: 'Open the letter', to: '/long-letter' },
  { id: 'remove', label: 'Delete', danger: true },
]

const FIELDS = {
  title: { kind: 'text', label: 'Title', required: true, maxLength: 40 },
  allDay: { kind: 'checkbox', label: 'All day' },
  day: { kind: 'date', label: 'Day' },
  guests: { kind: 'number', label: 'Guests' },
  colour: { kind: 'select', label: 'Colour', options: [{ value: 'green', label: 'Green' }, { value: 'red', label: 'Red' }] },
}

const TABS = [
  {
    title: 'Paper',
    fields: {
      size: {
        kind: 'section',
        title: 'Size',
        fields: {
          width: { kind: 'number', label: 'Width', unit: 'mm', least: 10, most: 500, value: 210, required: true },
          height: { kind: 'number', label: 'Height', unit: 'mm', least: 10, most: 500, value: null },
        },
      },
      look: {
        kind: 'section',
        title: 'Look',
        fields: {
          fill: { kind: 'colour', label: 'Fill', value: '#1a73e8', none: 'No fill' },
          font: { kind: 'text', label: 'Font', value: null, suggestions: ['Caladea', 'Carlito', 'Inter'] },
        },
      },
      even: { kind: 'checkbox', label: 'Even pages differ', value: null },
    },
  },
  { title: 'Margins', fields: { top: { kind: 'number', label: 'Top', unit: 'mm', required: true }, left: { kind: 'number', label: 'Left', unit: 'mm', value: 20 } } },
]

const LONG = `https://harbour.example/${'letters'.repeat(33)}`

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
  button('Emoji', (event) => surface.emoji({ at: event }))
  button('Far away', () => menu({ x: -500, y: 9000 }))
  button('Twice', async (event) => Promise.all([menu(event), menu(event)]))
  button('Dialog', () => dialog())
  button('Page', () => surface.dialog({ title: 'Page', confirm: 'Apply', columns: 2, tabs: TABS }))
  button('Split', () =>
    surface.dialog({
      title: 'Split the document',
      confirm: 'Split',
      columns: 2,
      fields: {
        how: { kind: 'select', label: 'Split', options: [{ value: 'count', label: 'After a number of pages' }, { value: 'size', label: 'By size' }] },
        pages: { kind: 'number', label: 'Pages per file', value: 1, least: 1, required: true, when: { field: 'how', is: 'count' } },
        limit: { kind: 'section', title: 'Size', fields: { most: { kind: 'number', label: 'Largest size', unit: 'MB', required: true } }, when: { field: 'how', is: 'size' } },
      },
    }),
  )
  button('Locked', () =>
    surface.dialog({
      title: 'Open Contract.pdf',
      confirm: 'Open',
      error: 'This password does not open the file',
      fields: {
        pages: { kind: 'fact', label: 'Pages', value: '12' },
        size: { kind: 'fact', label: 'Size', value: '3.4 MB' },
        secret: { kind: 'password', label: 'Password of the file', required: true, example: 'As you got it from the sender' },
        zoom: { kind: 'number', label: 'Scale', least: 1, most: 9, between: true, example: '1.5' },
      },
    }),
  )
  const COUNTS = { en: ['Pages', 'Words', 'Characters without spaces', 'Paragraphs that are not empty'], de: ['Seiten', 'Wörter', 'Zeichen ohne Leerzeichen', 'Absätze, die nicht leer sind'] }
  for (const [language, labels] of Object.entries(COUNTS))
    button(`Count ${language}`, () => surface.dialog({ title: 'Word count', fields: Object.fromEntries(labels.map((label, at) => [`f${at}`, { kind: 'fact', label, value: ['12', '4,210', '21,480', '96'][at] }])) }))
  button('Origin', () => surface.dialog({ title: 'Where it came from', fields: { from: { kind: 'fact', label: 'The folder the document was in before it was moved here', value: `/Harbour/${'Berths/'.repeat(20)}` } } }))
  button('Astray', () => surface.dialog({ title: 'x', confirm: 'x', fields: { pages: { kind: 'number', label: 'Pages', when: { field: 'gone', is: 1 } } } }))
  button('Long', () => surface.dialog({ title: `Open ${LONG.slice(0, 190)}`, description: LONG, confirm: 'Open', fields: { keep: { kind: 'checkbox', label: LONG.slice(0, 200) } } }))
  button('Same key', () => surface.dialog({ title: 'Page', confirm: 'Apply', tabs: [TABS[1], TABS[1]] }))
  button('Then', async (event) => ((await menu(event)) === 'edit' ? dialog() : null))
  const pier = (errors) => surface.dialog({ title: 'Name of the pier', confirm: 'Save', fields: { name: { kind: 'text', label: 'Name' } }, ...(errors ? { errors } : {}) })
  const waits = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
  button('Again', async () => {
    let answer = await pier()
    while (answer && answer.values.name !== 'Pier 7') answer = await pier({ name: 'There is no such pier' })
    return answer?.values
  })
  button('Insists', async () => (await pier()) ?? pier())
  button('Greedy', async (event) => (await menu(event)) && Promise.allSettled([menu(event), menu(event)]).then((all) => all.map(({ status, value }) => value ?? status)))
  button('Late', async () => (await pier()) && waits(5500).then(() => pier()))
  button('Pass on', async () => (await pier()) && surface.send('other'))
  button('By itself', async () => waits(6500).then(() => surface.send('echo')))
  button('Then opens', async () => (await pier()) && surface.open('https://elsewhere.test/unasked'))
  surface.onMessage(({ type }) => type === 'ask' && void pier().then(say, failed))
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
  const row = document.createElement('div')
  row.textContent = 'Row'
  row.style.cssText = 'height:80px'
  row.addEventListener('click', () => say('clicked'))
  surface.onHold(row, (event) => {
    row.textContent = 'Row, held'
    void menu(event).then(say, failed)
  })
  const forged = { bubbles: true, isPrimary: true, pointerId: 7, pointerType: 'touch', clientX: 5, clientY: 5 }
  row.dispatchEvent(new PointerEvent('pointerdown', forged))
  setTimeout(() => row.dispatchEvent(new PointerEvent('pointerup', forged)), 700)
  document.body.append(row, board, output)
  menu({ x: 1, y: 1 }).then(say, failed)
}
