addEventListener('message', function start(event) {
  if (event.source !== parent || !event.ports[0]) return
  removeEventListener('message', start)
  const port = event.ports[0]
  try {
    const source = URL.createObjectURL(new Blob([event.data], { type: 'text/javascript' }))
    const worker = new Worker(source)
    worker.onmessage = () => worker.terminate()
    worker.postMessage(null, [port])
  } catch (failure) {
    port.postMessage(JSON.stringify({ t: 'error', message: String(failure) }))
  }
})
