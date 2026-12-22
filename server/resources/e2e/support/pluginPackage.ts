import { generateKeyPairSync, sign } from 'node:crypto'
import { zstdCompressSync } from 'node:zlib'
import { expect, type Page } from '@playwright/test'

const BLOCK = 512

function octal(value: number, width: number): string {
  return `${value.toString(8).padStart(width - 1, '0')}\0`
}

function tarEntry(path: string, content: Buffer): Buffer {
  const header = Buffer.alloc(BLOCK)
  header.write(path, 0, 100)
  header.write(octal(0o644, 8), 100)
  header.write(octal(0, 8), 108)
  header.write(octal(0, 8), 116)
  header.write(octal(content.length, 12), 124)
  header.write(octal(0, 12), 136)
  header.write('        ', 148)
  header.write('0', 156)
  header.write('ustar\x0000', 257)
  header.write(octal(header.reduce((sum, byte) => sum + byte, 0), 7), 148)
  const padding = Buffer.alloc((BLOCK - (content.length % BLOCK)) % BLOCK)
  return Buffer.concat([header, content, padding])
}

export function buildPackage(files: Readonly<Record<string, string>>): Buffer {
  const entries = Object.entries(files).map(([path, content]) => tarEntry(path, Buffer.from(content)))
  return zstdCompressSync(Buffer.concat([...entries, Buffer.alloc(BLOCK * 2)]))
}

async function xsrfHeaders(page: Page): Promise<Record<string, string>> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  if (!cookie) throw new Error('no XSRF cookie')
  return { 'X-XSRF-TOKEN': decodeURIComponent(cookie.value), Accept: 'application/json' }
}

export async function uploadPackage(page: Page, bytes: Buffer) {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519')
  const publicKeyHex = publicKey.export({ type: 'spki', format: 'der' }).subarray(-32).toString('hex')
  await page.goto('/files')
  const headers = await xsrfHeaders(page)
  const registry = await page.request.post('/admin/store/registries', {
    headers,
    data: { name: `e2e ${publicKeyHex.slice(0, 12)}`, url: 'http://127.0.0.1:9/index.json', publicKeyEd25519: publicKeyHex },
  })
  expect(registry.status(), await registry.text()).toBe(200)
  return page.request.post('/admin/store/upload', {
    headers: { ...headers, 'Content-Type': 'application/octet-stream', 'X-Acloud-Signature': sign(null, bytes, privateKey).toString('hex') },
    data: bytes,
  })
}
