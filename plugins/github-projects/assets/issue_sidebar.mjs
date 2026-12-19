let ctx = {}

function render(branchName = null) {
  const nodes = [
    {
      kind: 'properties',
      items: [
        { label: 'Issue', value: String(ctx.issueKey ?? 'N/A') },
        { label: 'Branch', value: branchName ?? 'Not created yet' },
      ],
    },
    { kind: 'button', id: 'branch', label: 'Create feature branch', action: 'create_branch', payload: ctx, primary: true },
  ]
  self.postMessage({ type: 'render', nodes })
}

self.onmessage = (event) => {
  const msg = event.data
  if (!msg || typeof msg !== 'object') return
  if (msg.type === 'init') {
    ctx = msg.context ?? {}
    render()
  } else if (msg.type === 'event' && msg.action === 'create_branch') {
    self.postMessage({ type: 'rpc', id: 'br-1', action: 'create_branch', payload: ctx })
  } else if (msg.type === 'rpc:result' && msg.id === 'br-1') {
    const key = String(ctx.issueKey ?? 'issue').toLowerCase()
    render(msg.ok ? `feat/${key}` : 'Error')
  }
}
