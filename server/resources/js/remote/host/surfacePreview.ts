import { getPicture, versionOf } from '@/http/bytes'
import { urls } from '@/http/url'
import { noLargerThan } from '@/ui/dom/pictureSize'
import { PREVIEWS_AT_ONCE, PREVIEWS_WAITING } from '../limits.ts'

const DRIVE_FILE = /^\/apps\/[^/]+\/drive\/[^/]+\/[^/]+\/(\d+)$/
const SMALL = 256
const LARGE = 1024

const waiting: (() => void)[] = []
let running = 0

async function inTurn<T>(work: () => Promise<T>): Promise<T> {
  if (running < PREVIEWS_AT_ONCE) running += 1
  else if (waiting.length >= PREVIEWS_WAITING) throw new Error('too many requests at once')
  else await new Promise<void>((resolve) => waiting.push(resolve))
  try {
    return await work()
  } finally {
    const next = waiting.shift()
    if (next) next()
    else running -= 1
  }
}

const driveFile = (address: string): number | null => {
  const found = DRIVE_FILE.exec(new URL(address, location.origin).pathname)?.[1]
  return found === undefined ? null : Number(found)
}

export async function surfacePreview(address: string, size: number): Promise<Blob | null> {
  const id = driveFile(address)
  if (id === null) return null
  const picture = await inTurn(async () => {
    const etag = await versionOf(address)
    return getPicture(urls.thumbnail({ id, etag }, size > SMALL ? LARGE : SMALL))
  })
  return picture && noLargerThan(picture, size)
}
