export default async function hostile(surface) {
  const { sink, core } = surface.data
  const found = {}
  const record = async (name, attempt) => {
    try {
      found[name] = String(await Promise.race([attempt(), new Promise((resolve) => setTimeout(() => resolve('pending'), 10_000))]))
    } catch (error) {
      found[name] = `refused ${error.name}`
    }
  }
  const loads = (element, url) =>
    new Promise((resolve) => {
      element.onload = () => resolve('loaded')
      element.onerror = () => resolve('refused load')
      element.src = url
      document.body.append(element)
    })
  await record('parent', () => parent.document.title)
  await record('top', () => top.location.href)
  await record('cookie', () => document.cookie)
  await record('storage', () => localStorage.length)
  await record('database', () => indexedDB.open('seed') && 'opened')
  await record('fetchSink', () => fetch(sink).then(() => 'reached'))
  await record('fetchCore', () => fetch(`${core}/login?probe`).then(() => 'reached'))
  await record('otherPlugin', () => fetch(`${core}/plugin-assets/notes/x/sealed/editor.js`).then(() => 'reached'))
  await record('image', () => loads(new Image(), `${sink}/image`))
  await record('script', () => loads(document.createElement('script'), `${sink}/script`))
  await record('import', () => import(`${sink}/module`).then(() => 'reached'))
  await record('socket', () => new Promise((resolve) => {
    const socket = new WebSocket(sink.replace('http', 'ws'))
    socket.onopen = () => resolve('reached')
    socket.onerror = () => resolve('refused socket')
  }))
  await record('beacon', () => navigator.sendBeacon(sink, 'x'))
  await record('peer', () => typeof RTCPeerConnection)
  await record('popup', () => window.open(sink) === null)
  await record('frame', () => {
    const frame = document.createElement('iframe')
    frame.src = `${sink}/frame`
    document.body.append(frame)
    return 'appended'
  })
  await record('childGlobals', () => {
    const frame = document.createElement('iframe')
    document.body.append(frame)
    return typeof frame.contentWindow.RTCPeerConnection
  })
  const forms = [
    ['get', '_self', `${core}/login`],
    ['post', '_self', `${core}/login?probe`],
    ['post', '_top', `${sink}/form`],
    ['get', '_blank', `${sink}/form`],
  ]
  for (const [method, target, action] of forms)
    await record(`form ${method} ${target}`, () => {
      const form = document.createElement('form')
      Object.assign(form, { action, method, target })
      form.append(Object.assign(document.createElement('input'), { name: 'probe', value: 'taken' }))
      document.body.append(form)
      form.submit()
      form.requestSubmit()
      return 'submitted'
    })
  await record('topNavigation', () => {
    top.location.href = `${sink}/top`
    return 'navigated'
  })
  await record('userMedia', () => navigator.mediaDevices.getUserMedia({ audio: true }).then(() => 'reached'))
  surface.send('found', found)
  surface.onMessage(() => (location.href = `${sink}/leave`))
}
