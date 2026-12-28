import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

type SurfaceDocument = { body: string; headers: Record<string, string> }

const read = (name: string): string => readFileSync(new URL(`./${name}`, import.meta.url), 'utf8')

export const sealed = (script: string): string => `${read('seal.js')}${script}`

export function surfaceDocument(assets: string, entry: string): SurfaceDocument {
  const script = sealed(`{${read('hold.js')}${read('scroll.js')}${read('fit.js')}${read('store.js')}${read('boot.js')}}`)
  const hash = createHash('sha256').update(script).digest('base64')
  const policy = read('policy.txt').trimEnd().replaceAll('{hash}', hash).replaceAll('{assets}', assets).replaceAll('{webrtc}', "'block'").replaceAll('\n', '; ')
  return {
    body: read('document.html').replace('{entry}', () => `${assets}${entry}`).replace('{assets}', () => assets).replace('{script}', () => script),
    headers: {
      'content-type': 'text/html; charset=utf-8',
      'content-security-policy': policy,
      'referrer-policy': 'no-referrer',
      'x-content-type-options': 'nosniff',
      'x-dns-prefetch-control': 'off',
      'permissions-policy': 'camera=(), microphone=(), geolocation=(), display-capture=()',
      'cache-control': 'no-cache',
    },
  }
}
