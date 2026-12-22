import { existsSync, readFileSync } from 'node:fs'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { fileURLToPath } from 'node:url'
import { sealed, surfaceDocument } from '../js/remote/surface/document.ts'

export const SURFACE_ASSETS = 'e'.repeat(64)

const sources = fileURLToPath(new URL('../e2e-plugins/surface/', import.meta.url))
const scripts: Record<string, string> = { editor: 'editor.js', hostile: 'hostile.js' }

export function pluginSurface(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  const origin = `http://${request.headers.host ?? 'localhost'}`
  const document = new RegExp(`^/plugin-surface/easel/${SURFACE_ASSETS}/([a-z]+)$`).exec(path)
  if (document) {
    const script = scripts[document[1] ?? '']
    if (!script) return respond(response, 404)
    const { body, headers } = surfaceDocument(`${origin}/plugin-assets/easel/${SURFACE_ASSETS}/sealed/`, script)
    return respond(response, 200, headers, body)
  }
  if (path === '/apps/easel/files/sample') return respond(response, 200, { 'content-type': 'text/plain', 'content-security-policy': "default-src 'none'; sandbox" }, 'a sample letter')
  const asset = new RegExp(`^/plugin-assets/easel/${SURFACE_ASSETS}/sealed/([a-z]+\\.js)$`).exec(path)
  if (!asset) return path.startsWith('/plugin-assets/') && respond(response, 404)
  const file = `${sources}${asset[1]}`
  if (!existsSync(file)) return respond(response, 404)
  const headers = { 'content-type': 'text/javascript; charset=utf-8', 'access-control-allow-origin': '*', 'cross-origin-resource-policy': 'cross-origin', 'content-security-policy': "default-src 'none'; sandbox", 'x-content-type-options': 'nosniff' }
  return respond(response, 200, headers, sealed(readFileSync(file, 'utf8')))
}

function respond(response: ServerResponse, status: number, headers: Record<string, string> = {}, body = ''): true {
  response.writeHead(status, headers).end(body)
  return true
}
