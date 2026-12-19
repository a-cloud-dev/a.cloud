let ctx = {}

function render(status = 'OCR Indexed') {
  self.postMessage({
    type: 'render',
    nodes: [
      { kind: 'badge', label: status, tone: 'success' },
      {
        kind: 'properties',
        items: [
          { label: 'File', value: String(ctx.name ?? 'Document') },
          { label: 'Archive', value: 'Paperless-ngx (VPN)' },
        ],
      },
      { kind: 'button', id: 'ocr', label: 'Sync to Paperless', action: 'sync_ocr', payload: ctx, primary: true },
    ],
  })
}

self.onmessage = (event) => {
  const msg = event.data
  if (!msg || typeof msg !== 'object') return
  if (msg.type === 'init') {
    ctx = msg.context ?? {}
    render()
  } else if (msg.type === 'event' && msg.action === 'sync_ocr') {
    self.postMessage({ type: 'rpc', id: 'ocr-1', action: 'sync_ocr', payload: ctx })
  } else if (msg.type === 'rpc:result' && msg.id === 'ocr-1') {
    render(msg.ok ? 'Synced to Paperless' : 'Sync failed')
  }
}
