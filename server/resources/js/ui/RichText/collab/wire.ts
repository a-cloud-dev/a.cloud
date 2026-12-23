const CHUNK = 40_000
const SLICE = 32_768

export function toText(bytes: Uint8Array): string {
  let binary = ''
  for (let at = 0; at < bytes.length; at += SLICE) binary += String.fromCharCode(...bytes.subarray(at, at + SLICE))
  return btoa(binary)
}

export function fromText(text: string): Uint8Array {
  const binary = atob(text)
  const bytes = new Uint8Array(binary.length)
  for (let at = 0; at < binary.length; at += 1) bytes[at] = binary.charCodeAt(at)
  return bytes
}

export function inPieces(update: Uint8Array, id: string): string[] {
  const text = toText(update)
  const count = Math.max(1, Math.ceil(text.length / CHUNK))
  return Array.from({ length: count }, (_, at) => `${id} ${at} ${count} ${text.slice(at * CHUNK, (at + 1) * CHUNK)}`)
}

export class Pieces {
  private readonly open = new Map<string, readonly (string | undefined)[]>()

  take(op: string): Uint8Array | null {
    const [id = '', at, count, text = ''] = op.split(' ')
    const total = Number(count)
    if (total === 1) return fromText(text)
    const found = this.open.get(id) ?? Array.from({ length: total }, () => undefined)
    const next = found.map((piece, index) => (index === Number(at) ? text : piece))
    if (next.some((piece) => piece === undefined)) {
      this.open.set(id, next)
      return null
    }
    this.open.delete(id)
    return fromText(next.join(''))
  }

  get incomplete(): boolean {
    return this.open.size > 0
  }

  forget(): void {
    this.open.clear()
  }
}
