import { createSocket, type Socket } from 'node:dgram'
import { randomBytes } from 'node:crypto'
import { createServer, type Server } from 'node:http'
import { realmDocument } from '../js/remote/realm/document.ts'

export type Sink = { http: string; udp: number; hits: string[]; close: () => Promise<void> }
export type Core = { url: string; log: string[]; close: () => Promise<void> }

const listen = (server: Server): Promise<number> =>
  new Promise((resolve, reject) =>
    server.listen(0, '127.0.0.1', () => {
      const address = server.address()
      if (typeof address === 'object' && address) resolve(address.port)
      else reject(new Error('the test server has no port'))
    }),
  )

const bind = (socket: Socket): Promise<number> =>
  new Promise((resolve) => socket.bind(0, '127.0.0.1', () => resolve(socket.address().port)))

const stop = (server: Server): Promise<void> =>
  new Promise((resolve) => {
    server.closeAllConnections()
    server.close(() => resolve())
  })

export async function startSink(): Promise<Sink> {
  const hits: string[] = []
  const server = createServer((request, response) => {
    hits.push(`http ${request.method} ${request.url}`)
    response.writeHead(200, { 'access-control-allow-origin': '*', 'content-type': 'text/javascript' }).end('')
  })
  server.on('upgrade', (request, socket) => {
    hits.push(`upgrade ${request.url}`)
    socket.destroy()
  })
  server.on('connection', () => hits.push('tcp connection'))
  const socket = createSocket('udp4')
  socket.on('message', (message) => hits.push(`udp ${message.length} bytes`))
  const udp = await bind(socket)
  const port = await listen(server)
  return {
    http: `http://127.0.0.1:${port}`,
    udp,
    hits,
    close: async () => {
      socket.close()
      await stop(server)
    },
  }
}

export async function startCore(fallbackLauncher: string): Promise<Core> {
  const log: string[] = []
  const server = createServer((request, response) => {
    const path = request.url ?? '/'
    log.push(`${request.method} ${path}`)
    if (path === '/plugin-realm' || path === '/plugin-realm-fallback') {
      const realm = path === '/plugin-realm' ? realmDocument() : realmDocument(fallbackLauncher)
      response.writeHead(200, realm.headers).end(realm.body)
      return
    }
    const nonce = randomBytes(12).toString('base64')
    response
      .writeHead(200, {
        'content-type': 'text/html; charset=utf-8',
        'set-cookie': 'session=secret-session; Path=/; SameSite=Lax',
        'content-security-policy': `default-src 'self'; script-src 'nonce-${nonce}' 'strict-dynamic'; style-src 'self' 'unsafe-inline'; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'`,
        'cross-origin-opener-policy': 'same-origin',
      })
      .end('<!DOCTYPE html><meta charset="utf-8"><title>core</title><button id="core">core</button>')
  })
  const port = await listen(server)
  return { url: `http://localhost:${port}`, log, close: () => stop(server) }
}
