self.onmessage = (event) => {
  const port = event.ports[0]
  port.postMessage(JSON.stringify({ t: 'ready' }))
  const text = JSON.stringify({ t: 'pong' })
  setInterval(() => {
    for (let index = 0; index < 2000; index++) port.postMessage(text)
  }, 0)
}
