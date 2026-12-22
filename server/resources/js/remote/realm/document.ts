import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

export type RealmDocument = { body: string; headers: Record<string, string> }

export const realmLauncher = (): string => readFileSync(new URL('./launcher.js', import.meta.url), 'utf8')

export function realmPolicy(launcher: string): string {
  const hash = createHash('sha256').update(launcher).digest('base64')
  return [
    'sandbox allow-scripts',
    "default-src 'none'",
    `script-src 'sha256-${hash}' blob:`,
    'worker-src blob:',
    "connect-src 'none'",
    "form-action 'none'",
    "base-uri 'none'",
    "frame-ancestors 'self'",
  ].join('; ')
}

export function realmDocument(launcher: string = realmLauncher()): RealmDocument {
  return {
    body: `<!DOCTYPE html><meta charset="utf-8"><title>plugin</title><script>${launcher}</script>`,
    headers: {
      'content-type': 'text/html; charset=utf-8',
      'content-security-policy': realmPolicy(launcher),
      'referrer-policy': 'no-referrer',
      'x-content-type-options': 'nosniff',
      'x-dns-prefetch-control': 'off',
      'permissions-policy': 'camera=(), microphone=(), geolocation=()',
      'cache-control': 'no-cache',
    },
  }
}
