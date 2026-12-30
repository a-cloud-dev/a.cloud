import { existsSync, readFileSync } from 'node:fs'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { fileURLToPath } from 'node:url'
import { quayFile } from './quays.ts'
import { sealed, surfaceDocument } from '../js/remote/surface/document.ts'

export const SURFACE_ASSETS = 'e'.repeat(64)

const sources = fileURLToPath(new URL('../e2e-plugins/surface/', import.meta.url))
const built = fileURLToPath(new URL('../../public/build/plugin-fixtures/surfaces/', import.meta.url))
const EMPTY_MODULE = Buffer.from([0, 97, 115, 109, 1, 0, 0, 0])
const openHeaders = { 'access-control-allow-origin': '*', 'cross-origin-resource-policy': 'cross-origin', 'content-security-policy': "default-src 'none'; sandbox", 'x-content-type-options': 'nosniff' }
const scripts: Record<string, string> = { editor: 'editor.js', letter: 'letter.js', sheet: 'sheet.js', hostile: 'hostile.js', asking: 'asking.js', looks: 'looks.js', chosen: 'chosen.js', rows: 'rows.js', grows: 'grows.js', vault: 'vault.js', pictures: 'pictures.js' }

export function pluginSurface(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  const origin = `http://${request.headers.host ?? 'localhost'}`
  const document = new RegExp(`^/plugin-surface/(easel|cabinet)/${SURFACE_ASSETS}/([a-z]+)$`).exec(path)
  if (document) {
    const script = scripts[document[2] ?? '']
    if (!script) return respond(response, 404)
    const { body, headers } = surfaceDocument(`${origin}/plugin-assets/easel/${SURFACE_ASSETS}/sealed/`, script)
    return respond(response, 200, headers, body)
  }
  if (quayFile(request, response, path)) return true
  if (path === '/apps/easel/files/sample') return respond(response, 200, { 'content-type': 'text/plain', 'content-security-policy': "default-src 'none'; sandbox" }, 'a sample letter')
  if (path === `/plugin-assets/easel/${SURFACE_ASSETS}/sealed/engine.wasm`) return respond(response, 200, { ...openHeaders, 'content-type': 'application/wasm' }, EMPTY_MODULE)
  const styles = new RegExp(`^/plugin-assets/easel/${SURFACE_ASSETS}/sealed/((?:looks|chosen)\\.css)$`).exec(path)
  if (styles) return respond(response, 200, { ...openHeaders, 'content-type': 'text/css; charset=utf-8' }, readFileSync(`${built}${styles[1]}`))
  const asset = new RegExp(`^/plugin-assets/easel/${SURFACE_ASSETS}/sealed/([a-z]+\\.js)$`).exec(path)
  if (!asset) return path.startsWith('/plugin-assets/') && respond(response, 404)
  const file = `${existsSync(`${built}${asset[1]}`) ? built : sources}${asset[1]}`
  if (!existsSync(file)) return respond(response, 404)
  const headers = { ...openHeaders, 'content-type': 'text/javascript; charset=utf-8' }
  return respond(response, 200, headers, sealed(readFileSync(file, 'utf8')))
}

function respond(response: ServerResponse, status: number, headers: Record<string, string> = {}, body: string | Buffer = ''): true {
  response.writeHead(status, headers).end(body)
  return true
}
