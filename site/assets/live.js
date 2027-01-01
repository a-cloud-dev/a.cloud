import { catalog } from './catalog.js'

const { base } = document.body.dataset

async function picture(src, alt = '') {
  const image = new Image()
  image.src = src
  image.alt = alt
  image.decoding = 'async'
  await image.decode()
  image.width = image.naturalWidth
  image.height = image.naturalHeight
  return image
}

const pictures = async (wanted) => (await Promise.allSettled(wanted.map(({ src, alt }) => picture(src, alt)))).flatMap(({ value }) => value ?? [])

function repeat(list, items, fill) {
  const [first] = list.children
  const made = items.map((item, index) => {
    const one = first.cloneNode(true)
    fill(one, item, index)
    return one
  })
  list.replaceChildren(...made)
}

function say(place, app) {
  place.querySelectorAll('[data-is]').forEach((one) => (one.textContent = app[one.dataset.is]))
}

async function fillCard(card, app) {
  const [icon, [banner]] = await Promise.all([picture(app.icon), pictures(app.pictures.slice(0, 1))])
  card.dataset.app = app.id
  card.dataset.version = app.version
  card.querySelector('[data-icon]').src = icon.src
  card.querySelectorAll('a').forEach((link) => (link.href = app.url))
  card.querySelector('[data-picture]')?.replaceChildren(...(banner ? [banner] : []))
  say(card, app)
}

async function renewCards(list, { apps }) {
  const blank = list.parentElement.querySelector('template[data-card]').content.firstElementChild
  const shown = apps.filter((app) => !list.dataset.category || app.category === list.dataset.category)
  const old = new Map([...list.children].map((card) => [card.dataset.app, card]))
  const cards = await Promise.all(
    shown.map(async (app) => {
      const known = old.get(app.id)
      if (known?.dataset.version === app.version) return known
      const card = (known ?? blank).cloneNode(true)
      return fillCard(card, app).then(() => card, () => known)
    }),
  )
  const isSame = cards.length === list.children.length && cards.every((card, at) => card === list.children[at])
  if (!isSame) list.replaceChildren(...cards.filter(Boolean))
}

async function renewHighlight(place, { highlight }) {
  if (!highlight) return place.remove()
  const isSame = place.dataset.app === highlight.id && place.dataset.version === highlight.version
  if (!isSame) await fillCard(place, highlight)
}

function dropSteps({ apps }) {
  const gone = [...document.querySelectorAll('[data-step]')].filter((step) => !apps.some(({ id }) => id === step.dataset.step))
  gone.forEach((step) => {
    step.nextElementSibling?.querySelector('.line')?.remove()
    step.remove()
  })
}

function fillGallery(page, shots) {
  const gallery = page.querySelector('.gallery')
  const shot = page.querySelector('.shot')
  if (shots.length === 0) return [gallery, shot].forEach((one) => one.remove())
  repeat(gallery, shots, (item, image, at) => {
    const button = item.firstElementChild
    button.setAttribute('popovertarget', `shot-${at + 1}`)
    button.setAttribute('aria-label', `${button.getAttribute('aria-label')}${image.alt}`)
    button.classList.toggle('tall', image.height > image.width)
    button.replaceChildren(image.cloneNode())
  })
  const large = shots.map((image, at) => {
    const one = shot.cloneNode(true)
    one.id = `shot-${at + 1}`
    one.setAttribute('aria-label', image.alt)
    one.querySelector('img').replaceWith(image)
    one.querySelector('p').textContent = image.alt
    one.querySelector('.shut').setAttribute('popovertarget', one.id)
    for (const [side, to, isThere] of [['.back', at, at > 0], ['.on', at + 2, at + 1 < shots.length]]) {
      const button = one.querySelector(side)
      if (isThere) button.setAttribute('popovertarget', `shot-${to}`)
      else button.remove()
    }
    return one
  })
  shot.replaceWith(...large)
}

function fillDescription(place, blocks) {
  const made = blocks.map(({ text, list }) => {
    const block = document.createElement(list ? 'ul' : 'p')
    if (!list) block.textContent = text
    else block.append(...list.map((point) => Object.assign(document.createElement('li'), { textContent: point })))
    return block
  })
  place.replaceChildren(...made)
}

function fillReleases(place, releases) {
  if (releases.length === 0) return place.remove()
  const fill = (title, release) => {
    const time = title.querySelector('time')
    time.textContent = time.dateTime = release.date
    title.replaceChildren(`${release.version} `, time)
    repeat(title.nextElementSibling, release.entries, (item, entry) => (item.textContent = entry))
  }
  const [first, ...older] = releases
  fill(place.querySelector(':scope > h3'), first)
  const fold = place.querySelector('details')
  if (older.length === 0) return fold.remove()
  const [title, entries] = [fold.querySelector('h3'), fold.querySelector('ul')]
  const made = older.flatMap((release) => {
    const pair = document.createDocumentFragment()
    pair.append(title.cloneNode(true), entries.cloneNode(true))
    fill(pair.firstElementChild, release)
    return [...pair.children]
  })
  title.remove()
  entries.remove()
  fold.append(...made)
}

function fillRights(page, rights) {
  page.querySelectorAll('[data-group]').forEach((group) => {
    const own = rights.filter((right) => right.group === group.dataset.group)
    if (own.length === 0) return group.remove()
    group.querySelector('summary span span').textContent = own.map(({ title }) => title).join(' · ')
    repeat(group.querySelector('ul'), own, (item, { title, hint }) => {
      item.querySelector('b').textContent = title
      item.querySelector('span').textContent = hint
    })
  })
  if (rights.length > 0) page.querySelector('[data-nothing]').remove()
}

async function filled(app, shelves) {
  const [icon, shots] = await Promise.all([picture(app.icon), pictures(app.pictures)])
  const page = document.querySelector('template[data-new-page]').content.cloneNode(true)
  say(page, app)
  page.querySelector('[data-icon]').src = icon.src
  const shelf = page.querySelector('[data-shelf]')
  if (shelves.includes(app.category)) {
    shelf.href = `${base}apps/category/${app.category}/`
    shelf.textContent = app.shelf
  } else shelf?.remove()
  page.querySelector('.gallery').setAttribute('aria-label', app.name)
  fillGallery(page, shots)
  fillDescription(page.querySelector('.said'), app.description)
  fillReleases(page.querySelector('.news'), app.releases)
  fillRights(page, app.rights)
  const source = page.querySelector('[data-source]')
  if (app.source) source.querySelector('a').href = app.source
  else source.remove()
  return page
}

async function renewPage(main, { apps, built, shelves }) {
  const asked = main.dataset.page || new URLSearchParams(location.search).get('id')
  if (!main.dataset.page && Object.hasOwn(built, asked)) return location.replace(`${base}apps/${asked}/`)
  const app = apps.find(({ id }) => id === asked)
  if (!app) return main.replaceChildren(document.querySelector('template[data-gone]').content.cloneNode(true))
  if (app.version === main.dataset.version) return
  main.replaceChildren(await filled(app, shelves))
  main.dataset.version = app.version
  if (!main.dataset.page) document.title = `${app.name} · ${document.title}`
}

async function renew() {
  const places = { '[data-apps]': renewCards, '[data-highlight]': renewHighlight, 'main[data-page]': renewPage }
  const wanted = Object.entries(places).flatMap(([name, work]) => [...document.querySelectorAll(name)].map((place) => [place, work]))
  if (wanted.length === 0) return
  const now = await catalog(base)
  if (!now) return
  dropSteps(now)
  await Promise.allSettled(wanted.map(([place, work]) => work(place, now)))
}

renew()
