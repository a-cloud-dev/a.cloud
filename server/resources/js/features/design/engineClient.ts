import { RequestWorker } from '@/ui/editor/engine/RequestWorker'
import type { DesignAction, DesignRender, DesignSnapshot } from './model'

const DESIGN_MIME = 'application/vnd.figcraft+zip'
const MAX_BYTES = 32 * 1024 * 1024
const MAX_PIXELS = 16_777_216

type NativeRender = {
  bytes: ArrayBuffer
  x: number
  y: number
  width: number
  height: number
  pixelWidth?: number
  pixelHeight?: number
  mime?: 'image/png' | 'image/svg+xml'
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null
}

function hasBounds(value: Record<string, unknown>): boolean {
  return [value.x, value.y, value.width, value.height].every((part) => typeof part === 'number' && Number.isFinite(part))
}

function isLayer(value: unknown): boolean {
  return isRecord(value) && hasBounds(value) && typeof value.id === 'string'
    && (typeof value.parentId === 'string' || value.parentId === null)
    && typeof value.kind === 'string' && typeof value.name === 'string'
    && typeof value.visible === 'boolean' && typeof value.locked === 'boolean'
    && typeof value.rotation === 'number' && Number.isFinite(value.rotation)
    && isRecord(value.bounds) && hasBounds(value.bounds)
    && (value.fill === undefined || value.fill === null || typeof value.fill === 'string')
}

function isSnapshot(value: unknown): value is DesignSnapshot {
  return !(!isRecord(value) || typeof value.name !== 'string' || typeof value.pageId !== 'string'
    || !Array.isArray(value.pages) || value.pages.length > 10_000 || !value.pages.every((page: unknown) => isRecord(page) && typeof page.id === 'string' && typeof page.name === 'string')
    || !Array.isArray(value.layers) || value.layers.length > 100_000 || !value.layers.every(isLayer)
    || !Array.isArray(value.issues) || !value.issues.every((issue: unknown) => typeof issue === 'string'))
}

function snapshot(value: unknown): DesignSnapshot {
  if (!isSnapshot(value)) throw new TypeError('Invalid design document response')
  return value
}

function isRender(value: unknown): value is NativeRender {
  return isRecord(value) && hasBounds(value) && value.bytes instanceof ArrayBuffer
    && (value.mime === undefined || value.mime === 'image/png' || value.mime === 'image/svg+xml')
    && (value.pixelWidth === undefined || (typeof value.pixelWidth === 'number' && value.pixelWidth > 0 && Number.isFinite(value.pixelWidth)))
    && (value.pixelHeight === undefined || (typeof value.pixelHeight === 'number' && value.pixelHeight > 0 && Number.isFinite(value.pixelHeight)))
}

export type DesignPeer = {
  id: number
  name: string
  color: string
  cursor: { pageId: string; x: number; y: number } | null
}

function isDesignPeer(value: unknown): value is DesignPeer {
  if (!isRecord(value) || typeof value.id !== 'number' || typeof value.name !== 'string' || typeof value.color !== 'string') return false
  return value.cursor === null || (isRecord(value.cursor) && typeof value.cursor.pageId === 'string'
    && typeof value.cursor.x === 'number' && Number.isFinite(value.cursor.x)
    && typeof value.cursor.y === 'number' && Number.isFinite(value.cursor.y))
}

export type DesignLiveUpdate = {
  snapshot?: DesignSnapshot
  frames: readonly ArrayBuffer[]
  pending: boolean
  readOnly: boolean
  peers: readonly DesignPeer[]
  state: 'joining' | 'live' | 'fenced'
}

function liveUpdate(value: unknown): DesignLiveUpdate {
  if (!isRecord(value) || typeof value.pending !== 'boolean' || typeof value.readOnly !== 'boolean'
    || (value.state !== 'joining' && value.state !== 'live' && value.state !== 'fenced')
    || !Array.isArray(value.frames) || value.frames.length > 32
    || !value.frames.every((frame: unknown) => frame instanceof ArrayBuffer && frame.byteLength > 0 && frame.byteLength <= 2 * 1024 * 1024)) throw new TypeError('Invalid live Design response')
  return {
    snapshot: value.snapshot === undefined || value.snapshot === null ? undefined : snapshot(value.snapshot),
    frames: value.frames,
    pending: value.pending,
    readOnly: value.readOnly,
    peers: Array.isArray(value.peers) ? value.peers.slice(0, 128).filter(isDesignPeer) : [],
    state: value.state,
  }
}

function nativeArchive(bytes: unknown): ArrayBuffer {
  if (!(bytes instanceof ArrayBuffer) || bytes.byteLength < 4 || bytes.byteLength > MAX_BYTES
    || new DataView(bytes).getUint32(0, true) !== 0x04034b50) throw new TypeError('Editor did not return a native FigCraft archive')
  return bytes
}

export class DesignEngine {
  private renderUrl: string | null = null

  constructor(private readonly port: RequestWorker) {}

  async open(fileName: string, bytes: Uint8Array): Promise<DesignSnapshot> {
    if (!bytes.byteLength || bytes.byteLength > MAX_BYTES) throw new RangeError('Design file exceeds the browser limit')
    const native = fileName.toLowerCase().endsWith('.figcraft')
    if (!native && !fileName.toLowerCase().endsWith('.fig')) throw new TypeError('Unsupported design file')
    const copy = bytes.slice().buffer
    return snapshot(await this.port.request({ op: 'open', args: { name: fileName, format: native ? 'figcraft' : 'fig' }, bytes: copy }, [copy]))
  }

  async run(action: DesignAction): Promise<DesignSnapshot> {
    return snapshot(await this.port.request(action))
  }

  async liveHello(): Promise<ArrayBuffer> {
    const bytes = await this.port.request({ op: 'live.hello' })
    if (!(bytes instanceof ArrayBuffer) || !bytes.byteLength || bytes.byteLength > 2 * 1024 * 1024) throw new TypeError('Invalid Design live handshake')
    return bytes
  }

  async liveApply(bytes: ArrayBuffer): Promise<DesignLiveUpdate> {
    return liveUpdate(await this.port.request({ op: 'live.apply', bytes }, [bytes]))
  }

  async liveRun(action: DesignAction): Promise<DesignLiveUpdate> {
    return liveUpdate(await this.port.request(action))
  }

  async livePresence(point: { x: number; y: number } | null, selection: readonly string[]): Promise<DesignLiveUpdate> {
    return liveUpdate(await this.port.request({ op: 'live.presence', args: { ...(point ?? {}), selection: selection.slice(0, 32) } }))
  }

  async liveFence(): Promise<DesignLiveUpdate> {
    return liveUpdate(await this.port.request({ op: 'live.fence' }))
  }

  async render(): Promise<DesignRender> {
    const result = await this.port.request({ op: 'render' })
    if (!isRender(result)) throw new TypeError('Invalid design preview')
    const { bytes, x, y, width, height, pixelWidth, pixelHeight } = result
    if (!(bytes instanceof ArrayBuffer) || !bytes.byteLength || bytes.byteLength > MAX_BYTES
      || ![x, y, width, height].every(Number.isFinite) || width <= 0 || height <= 0
      || (pixelWidth ?? width) * (pixelHeight ?? height) > MAX_PIXELS) throw new RangeError('Invalid design preview')
    const mime = result.mime ?? 'image/png'
    if (mime !== 'image/png' && mime !== 'image/svg+xml') throw new TypeError('Unsupported design preview')
    this.releaseRender()
    const url = URL.createObjectURL(new Blob([bytes], { type: mime }))
    this.renderUrl = url
    return { url, x, y, width, height }
  }

  async save(): Promise<ArrayBuffer> {
    return nativeArchive(await this.port.request({ op: 'save' }))
  }

  async liveCopy(): Promise<ArrayBuffer> {
    return nativeArchive(await this.port.request({ op: 'live.copy' }))
  }

  private releaseRender() {
    if (this.renderUrl) URL.revokeObjectURL(this.renderUrl)
    this.renderUrl = null
  }

  dispose() {
    this.releaseRender()
    this.port.stop()
  }
}

export function startDesignEngine(version: string): DesignEngine {
  const asset = `/plugin-assets/design/${encodeURIComponent(version)}/assets/design-worker.js`
  return new DesignEngine(new RequestWorker(new Worker(asset, { type: 'module', name: 'a.cloud Design engine' })))
}

export function designCopyName(fileName: string): string {
  return `${fileName.replace(/\.(fig|figcraft)$/i, '')}.figcraft`
}

export { DESIGN_MIME }
