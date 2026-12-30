;(() => {
  const { entry, assets } = document.currentScript.dataset
  const LATE_FOCUS_MS = 1000
  const HOLDS_LETTERS_MS = 1000
  const TOLD_AGAIN_MS = 1000
  const TELLS_STANDING_MS = 100
  const SETTLES_MS = 1500
  const MOST_PLACES = 20
  const LONGEST_PATH = 300
  const ACTS = ['wheel', 'pointerdown', 'keydown']
  const WRITTEN = ['beforeinput', 'input', 'compositionstart', 'compositionupdate', 'paste', 'cut']
  const WRITING_KEYS = new Set(['Enter', 'Backspace', 'Delete', 'Process', 'Dead', 'Unidentified'])
  const PRESSED = ['button', 'checkbox', 'color', 'file', 'image', 'radio', 'range', 'reset', 'submit'].map((type) => `input[type="${type}"]`)
  const CONTROL = ['a[href]', 'button', 'select', 'summary', ...PRESSED].join()
  const FIELD = 'input, textarea, [contenteditable]'
  const SEARCH_KEY = 'k'
  const HOLDS_LETTERS = `${['input', 'textarea', 'select'].map((name) => `${name}:not(${PRESSED.join()})`).join()}, [role="textbox"], [data-typing-area], [data-typing-area] *, [role="combobox"], [role="combobox"] *, [role="listbox"], [role="listbox"] *, [role="menu"], [role="menu"] *`
  const apply = Reflect.apply
  const getter = (type, name) => (type ? Object.getOwnPropertyDescriptor(type.prototype, name)?.get : undefined)
  const dataOf = getter(MessageEvent, 'data')
  const activeOf = getter(window.UserActivation, 'isActive')
  const activation = navigator.userActivation
  const clicked = () => activeOf !== undefined && apply(activeOf, activation, []) === true
  addEventListener('message', function start(event) {
    if (event.source !== parent || !event.ports[0]) return
    removeEventListener('message', start)
    run(event.ports[0], event.data)
  })

  const tellWriting = (tellShell) => {
    let place = null
    let toldAt = 0
    const innermost = (event) => event.composedPath()[0]
    const is = (target, selector) => target instanceof Element && target.matches(selector)
    const wrote = (event) => {
      const target = innermost(event)
      if (is(target, CONTROL)) return
      place = target
      if (toldAt !== 0 && performance.now() - toldAt < TOLD_AGAIN_MS) return
      toldAt = performance.now()
      tellShell({ t: 'writing' })
    }
    const pressed = (event) => {
      const isShortcut = (event.ctrlKey || event.metaKey) && !event.getModifierState('AltGraph')
      if (!isShortcut && (event.key.length === 1 || WRITING_KEYS.has(event.key))) wrote(event)
    }
    const left = (event) => {
      if (toldAt === 0 || innermost(event) !== place || document.activeElement === event.target || is(event.relatedTarget, FIELD) && !is(event.relatedTarget, CONTROL)) return
      toldAt = 0
      tellShell({ t: 'left' })
    }
    WRITTEN.forEach((name) => addEventListener(name, wrote, true))
    addEventListener('keydown', pressed, true)
    addEventListener('focusout', left, true)
  }

  const holdLetters = (tellShell) => {
    const over = new AbortController()
    const { signal } = over
    const pressed = (event) => {
      if (event.ctrlKey || event.metaKey) return
      event.preventDefault()
      event.stopImmediatePropagation()
      if (event.key.length === 1) tellShell({ t: 'typed', letter: event.key })
    }
    addEventListener('keydown', pressed, { capture: true, signal })
    addEventListener('blur', () => over.abort(), { signal })
    setTimeout(() => over.abort(), HOLDS_LETTERS_MS)
  }

  const isWriting = (event) => {
    const [target] = event.composedPath()
    return event.isComposing || (target instanceof HTMLElement && (target.isContentEditable || target.matches(HOLDS_LETTERS)))
  }

  const keepStanding = (stood, tellShell) => {
    const page = document.documentElement
    const pathOf = (element) => (element.parentElement ? `${pathOf(element.parentElement)}.${[...element.parentElement.children].indexOf(element)}` : '')
    const elementAt = (path) => path.split('.').slice(1).reduce((element, at) => element?.children[at], page)
    const places = new Map(Object.entries(stood))
    let telling
    let returning = places.size > 0
    const tell = () => tellShell({ t: 'stood', stood: Object.fromEntries([...places].slice(-MOST_PLACES)) })
    const scrolled = ({ target }) => {
      const element = target === document ? document.scrollingElement : target
      if (returning || !(element instanceof Element) || !element.isConnected) return
      const path = pathOf(element)
      if (path.length > LONGEST_PATH) return
      places.delete(path)
      places.set(path, [element.scrollLeft, element.scrollTop])
      clearTimeout(telling)
      telling = setTimeout(tell, TELLS_STANDING_MS)
    }
    addEventListener('scroll', scrolled, true)
    if (!returning) return () => {}
    return () => {
      const until = performance.now() + SETTLES_MS
      const back = setInterval(() => {
        for (const [path, [left, top]] of places) elementAt(path)?.scrollTo({ left, top, behavior: 'instant' })
        if (performance.now() > until) over()
      }, 50)
      const over = () => {
        clearInterval(back)
        ACTS.forEach((name) => removeEventListener(name, over, true))
        returning = false
        tell()
      }
      ACTS.forEach((name) => addEventListener(name, over, true))
    }
  }

  const run = async (port, init) => {
    const tellShell = port.postMessage.bind(port)
    tellShell({ t: 'started' })
    ;[tellWriting, tellScrolling].forEach((start) => start(tellShell))
    const comeBack = init.stood && keepStanding(init.stood, tellShell)
    const root = document.documentElement
    const heard = { data: new Set(), theme: new Set(), message: new Set(), files: new Set(), focus: new Set(), stayed: new Set() }
    let unheardFocus = false
    const waiting = new Map()
    const held = []
    let asked = 0
    const state = { data: init.data, theme: init.theme, files: init.files }

    const tell = (name, value) => heard[name].forEach((listener) => listener(value))
    const listen = (name) => (listener) => {
      heard[name].add(listener)
      if (name === 'message') held.splice(0).forEach(listener)
      if (name === 'focus' && unheardFocus) {
        unheardFocus = false
        listener(null)
      }
      return () => heard[name].delete(listener)
    }
    const ask = (message, transfer) =>
      new Promise((resolve, reject) => {
        waiting.set(++asked, { resolve, reject })
        tellShell({ ...message, id: asked }, transfer)
      })

    const reach = (message) => (clicked() ? ask(message) : Promise.reject(new Error('only right after a click or key press in the surface')))

    const paint = (theme) => {
      state.theme = theme
      root.classList.toggle('dark', theme.dark)
      root.lang = theme.locale
      root.style.colorScheme = theme.dark ? 'dark' : 'light'
      for (const [name, value] of Object.entries(theme.tokens)) root.style.setProperty(`--${name}`, value)
    }

    const rooms = new Map()
    const roomOf = (kind, id) => `${kind}/${id}`
    const told = {
      joined: (handlers, message) => {
        handlers.onSnapshot?.({ version: message.version, write: message.write, snapshot: message.snapshot })
        if (message.ops.length > 0) handlers.onOps?.(message.ops)
      },
      ops: (handlers, message) => handlers.onOps?.(message.ops),
      presence: (handlers, message) => handlers.onPresence?.(message.members),
      signal: (handlers, message) => handlers.onSignal?.(message.from, JSON.parse(message.data)),
      rights: (handlers, message) => handlers.onRights?.(message.write),
      closed: (handlers, message) => handlers.onClosed?.(message.reason),
    }
    const join = async (kind, id, handlers) => {
      rooms.set(roomOf(kind, id), handlers)
      const act = (op, data = null) => ask({ t: 'live', op, kind, room: id, data })
      await act('join')
      return Object.freeze({
        send: (ops, { after, batch }) => act('send', batch === undefined ? { after, ops } : { after, ops, batch }),
        presence: (state) => act('presence', state),
        signal: (data) => act('signal', data),
        last: (more) => act('last', more),
        snapshot: (version, data) => act('snapshot', { version, data }),
        leave: () => {
          rooms.delete(roomOf(kind, id))
          return act('leave')
        },
      })
    }

    const giveFocus = () => {
      if (heard.focus.size === 0) unheardFocus = true
      else tell('focus', null)
    }

    const onceFocused = (run) => {
      if (document.hasFocus()) run()
      addEventListener('focus', run, { once: true, signal: AbortSignal.timeout(LATE_FOCUS_MS) })
    }
    const choose = (message) => {
      const had = document.activeElement
      const back = () => (document.activeElement === had || document.activeElement === document.body) && had.focus()
      return ask({ ...message, clicked: clicked() }).finally(() => had instanceof HTMLElement && had !== document.body && onceFocused(back))
    }

    const receive = {
      live: ({ kind, room, message }) => {
        const handlers = rooms.get(roomOf(kind, room))
        if (handlers) told[message.t]?.(handlers, message)
      },
      data: ({ data }) => tell('data', (state.data = data)),
      files: ({ files }) => tell('files', (state.files = files)),
      theme: ({ theme }) => (paint(theme), tell('theme', theme)),
      foot: ({ px }) => root.style.setProperty('--foot-room', `${px}px`),
      focus: () => onceFocused(giveFocus),
      stayed: () => tell('stayed', null),
      message: ({ type, data }) => {
        const message = { type, data }
        if (heard.message.size === 0) return void (held.length < 100 && held.push(message))
        tell('message', message)
      },
      reply: ({ id, value, error, code }) => {
        const answer = waiting.get(id)
        if (!waiting.delete(id)) return
        if (error === undefined) return answer.resolve(value)
        answer.reject(code === undefined ? new Error(error) : Object.assign(new Error(error), { code }))
      },
    }
    port.onmessage = (event) => {
      const data = apply(dataOf, event, [])
      receive[data.t]?.(data)
    }

    const anchorOf = (at) => {
      const thing = at instanceof Element ? at : at instanceof Event && (at.clientX || at.clientY) ? undefined : at.target
      if (thing instanceof Element) {
        const { x, y, width, height } = thing.getBoundingClientRect()
        return { x, y, width, height }
      }
      return { x: at instanceof Event ? at.clientX : at.x, y: at instanceof Event ? at.clientY : at.y, width: 0, height: 0 }
    }

    const byKey = (at) => at instanceof Element || at instanceof KeyboardEvent || (at instanceof MouseEvent && (at.type === 'contextmenu' ? at.button !== 2 : at.detail === 0 && !at.pointerType))

    paint(init.theme)
    addEventListener('pointerdown', (event) => event.isTrusted && !document.hasFocus() && focus(), true)
    addEventListener('keydown', (event) => {
      if (event.defaultPrevented || event.repeat) return
      if (init.coreKeys.includes(event.key) && !event.metaKey && !event.ctrlKey && !isWriting(event)) return tellShell({ t: 'coreKey', key: event.key })
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return
      const key = event.key.toLowerCase()
      if (!init.shortcuts.includes(key)) return
      event.preventDefault()
      tellShell({ t: 'shortcut', key, meta: event.metaKey, ctrl: event.ctrlKey })
      if (key === SEARCH_KEY) holdLetters(tellShell)
    })

    const surface = Object.freeze({
      assets,
      get data() {
        return state.data
      },
      get theme() {
        return state.theme
      },
      get files() {
        return state.files
      },
      onData: listen('data'),
      onTheme: listen('theme'),
      onFiles: listen('files'),
      onMessage: listen('message'),
      onFocus: listen('focus'),
      onStay: listen('stayed'),
      menu: (entries, { at, label }) => choose({ t: 'menu', anchor: anchorOf(at), keyboard: byKey(at), label, entries }),
      emoji: ({ at }) => choose({ t: 'emoji', anchor: anchorOf(at), keyboard: byKey(at) }),
      onHold,
      dialog: ({ title, description, confirm, danger, columns, fields, tabs, error, errors }) => choose({ t: 'dialog', title, description, confirm, danger, columns, fields, tabs, error, errors }),
      open: (address) => reach({ t: 'open', address }),
      download: (name, blob) => reach({ t: 'download', name, blob }),
      send: (type, data = null) => tellShell({ t: 'send', type, data }),
      read: (name) => ask({ t: 'read', name }),
      preview: (name, { size }) => ask({ t: 'preview', name, size: Math.min(1024, Math.max(1, Math.round(size))) }),
      fontList: () => ask({ t: 'fontList' }),
      font: (family, weight, style, text = null) => ask({ t: 'font', family, weight, style, text }),
      upload: (name, blob) => ask({ t: 'upload', name, blob }),
      print: () => print(),
      live: Object.freeze({ join }),
      store: storeOf(ask),
    })

    try {
      await Promise.all(
        init.fonts.map(async ({ family, style, weight, bytes }) => {
          const face = new FontFace(family, bytes, { style, weight })
          await face.load()
          document.fonts.add(face)
        }),
      )
      const module = await import(entry)
      await module.default(surface)
      if (init.fits) tellHeight(tellShell)
      tellShell({ t: 'ready' })
      comeBack?.()
      requestAnimationFrame(() => requestAnimationFrame(() => tellShell({ t: 'painted' })))
    } catch (failure) {
      tellShell({ t: 'error', message: String(failure).slice(0, 2000) })
    }
  }
})()
