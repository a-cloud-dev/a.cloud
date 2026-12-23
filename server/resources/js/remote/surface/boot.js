;(() => {
  const { entry, assets } = document.currentScript.dataset
  addEventListener('message', function start(event) {
    if (event.source !== parent || !event.ports[0]) return
    removeEventListener('message', start)
    run(event.ports[0], event.data)
  })

  const run = async (port, init) => {
    const root = document.documentElement
    const heard = { data: new Set(), theme: new Set(), message: new Set(), files: new Set() }
    const waiting = new Map()
    const held = []
    let asked = 0
    const state = { data: init.data, theme: init.theme, files: init.files }

    const tell = (name, value) => heard[name].forEach((listener) => listener(value))
    const listen = (name) => (listener) => {
      heard[name].add(listener)
      if (name === 'message') held.splice(0).forEach(listener)
      return () => heard[name].delete(listener)
    }
    const ask = (message, transfer) =>
      new Promise((resolve, reject) => {
        waiting.set(++asked, { resolve, reject })
        port.postMessage({ ...message, id: asked }, transfer)
      })

    const paint = (theme) => {
      state.theme = theme
      root.classList.toggle('dark', theme.dark)
      root.lang = theme.locale
      root.style.colorScheme = theme.dark ? 'dark' : 'light'
      for (const [name, value] of Object.entries(theme.tokens)) root.style.setProperty(`--${name}`, value)
    }

    const receive = {
      data: ({ data }) => tell('data', (state.data = data)),
      files: ({ files }) => tell('files', (state.files = files)),
      theme: ({ theme }) => {
        paint(theme)
        tell('theme', theme)
      },
      message: ({ type, data }) => {
        const message = { type, data }
        if (heard.message.size === 0) return void (held.length < 100 && held.push(message))
        tell('message', message)
      },
      reply: ({ id, value, error }) => {
        const answer = waiting.get(id)
        waiting.delete(id)
        if (!answer) return
        if (error === undefined) answer.resolve(value)
        else answer.reject(new Error(error))
      },
    }
    port.onmessage = ({ data }) => receive[data.t]?.(data)

    paint(init.theme)
    addEventListener('keydown', (event) => {
      if (event.defaultPrevented || event.repeat || !(event.metaKey || event.ctrlKey) || event.altKey) return
      const key = event.key.toLowerCase()
      if (!init.shortcuts.includes(key)) return
      event.preventDefault()
      port.postMessage({ t: 'shortcut', key, meta: event.metaKey, ctrl: event.ctrlKey })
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
      send: (type, data = null) => port.postMessage({ t: 'send', type, data }),
      read: (name) => ask({ t: 'read', name }),
      upload: (name, blob) => ask({ t: 'upload', name, blob }),
      print: () => print(),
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
      port.postMessage({ t: 'ready' })
      requestAnimationFrame(() => requestAnimationFrame(() => port.postMessage({ t: 'painted' })))
    } catch (failure) {
      port.postMessage({ t: 'error', message: String(failure).slice(0, 2000) })
    }
  }
})()
