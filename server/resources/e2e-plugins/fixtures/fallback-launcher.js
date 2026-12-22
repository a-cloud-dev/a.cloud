addEventListener('message', function start(event) {
  if (event.source !== parent || !event.ports[0]) return
  removeEventListener('message', start)
  window.__port = event.ports[0]
  const script = document.createElement('script')
  script.src = URL.createObjectURL(new Blob([event.data], { type: 'text/javascript' }))
  script.onerror = () => window.__port.postMessage(JSON.stringify({ name: 'script', outcome: 'blocked: error event' }))
  document.documentElement.append(script)
})
