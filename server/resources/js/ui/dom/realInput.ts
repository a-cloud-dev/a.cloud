type Trusted = { isTrusted: boolean }
type Key = Trusted & { key?: string; code: string; repeat: boolean }
export type RealInput = { down: number; at: number; target: EventTarget | null; typed: boolean }

const WRITTEN_IN = 'textarea, [contenteditable="true"], input:not([type="checkbox"], [type="radio"], [type="button"], [type="submit"])'

const isWritten = (key: string | undefined, target: EventTarget | null): boolean =>
  key !== 'Enter' && typeof Element !== 'undefined' && target instanceof Element && target.closest(WRITTEN_IN) !== null

const SILENT: ReadonlySet<string | undefined> = new Set([undefined, '', 'Unidentified', 'Process', 'Tab', 'Escape', 'Shift', 'Control', 'Alt', 'AltGraph', 'Meta', 'CapsLock', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End'])

export function createInputs() {
  const held = new Map<string, number>()
  let pointer: number | null = null
  let last: RealInput | null = null
  let stirred = -Infinity
  return {
    keyDown: ({ isTrusted, key, code, repeat }: Key, target: EventTarget | null, now: number) => {
      if (!isTrusted) return
      stirred = now
      if (repeat || SILENT.has(key)) return
      const down = held.get(code) ?? now
      held.set(code, down)
      last = { down, at: now, target, typed: isWritten(key, target) }
    },
    keyUp: ({ code }: { code: string }) => void held.delete(code),
    pointerDown: ({ isTrusted }: Trusted, now: number) => {
      if (!isTrusted) return
      stirred = now
      pointer = now
    },
    pointerUp: ({ isTrusted }: Trusted, target: EventTarget | null, now: number) => {
      if (!isTrusted || pointer === null) return
      last = { down: pointer, at: now, target, typed: false }
      pointer = null
    },
    pointerCancel: () => {
      pointer = null
    },
    letGo: () => held.clear(),
    last: () => last,
    stirred: () => stirred,
  }
}

const inputs = createInputs()
const listeners = new Set<(input: RealInput) => void>()

const tell = (): void => {
  const input = inputs.last()
  if (input) listeners.forEach((listener) => listener(input))
}

if (typeof document !== 'undefined') {
  const now = () => performance.now()
  document.addEventListener('pointerdown', (event) => inputs.pointerDown(event, now()), true)
  document.addEventListener('pointercancel', inputs.pointerCancel, true)
  document.addEventListener('pointerup', (event) => {
    inputs.pointerUp(event, event.target, now())
    tell()
  }, true)
  document.addEventListener('keydown', (event) => {
    inputs.keyDown(event, event.target, now())
    tell()
  }, true)
  document.addEventListener('keyup', inputs.keyUp, true)
  window.addEventListener('blur', inputs.letGo)
}

export const lastInput = inputs.last

export const lastStir = inputs.stirred

export function onInput(listener: (input: RealInput) => void): () => void {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

export const isPressedNow = (): boolean => navigator.userActivation?.isActive === true

export const isPressedInFrame = (): boolean => isPressedNow() && document.activeElement instanceof HTMLIFrameElement
