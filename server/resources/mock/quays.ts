import type { IncomingMessage, ServerResponse } from 'node:http'
import { crc32, deflateSync } from 'node:zlib'

const PLAN = '/apps/easel/drive/u/download/12'
const ETAG = 'plan-1'
const STEPS = ['256', '1024']

export const QUAY_FILES = { plan: `${PLAN}?signature=a`, sample: '/apps/easel/files/sample' }

function chunk(name: string, bytes: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(name), bytes])
  const size = Buffer.alloc(4)
  const sum = Buffer.alloc(4)
  size.writeUInt32BE(bytes.length)
  sum.writeUInt32BE(crc32(body))
  return Buffer.concat([size, body, sum])
}

function grayPng(width: number, height: number): Buffer {
  const head = Buffer.alloc(13)
  head.writeUInt32BE(width, 0)
  head.writeUInt32BE(height, 4)
  head.writeUInt8(8, 8)
  const rows = Buffer.alloc((width + 1) * height, 128)
  for (let at = 0; at < height; at += 1) rows[at * (width + 1)] = 0
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', head), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))])
}

export function quayFile(request: IncomingMessage, response: ServerResponse, path: string): boolean {
  const query = new URL(request.url ?? '/', 'http://local').searchParams
  if (path === PLAN) {
    const isSigned = query.get('signature') === 'a'
    response.writeHead(isSigned ? 200 : 403, { etag: `"${ETAG}"`, 'content-type': 'text/plain', 'content-disposition': 'attachment; filename="plan.txt"' }).end(request.method === 'HEAD' ? undefined : 'The plan of the quays')
    return true
  }
  if (path !== '/files/12/thumbnail') return false
  const size = query.get('size') ?? ''
  if (!STEPS.includes(size) || query.get('v') !== ETAG) response.writeHead(400).end()
  else response.writeHead(200, { 'content-type': 'image/png' }).end(grayPng(Number(size), Number(size) / 2))
  return true
}
