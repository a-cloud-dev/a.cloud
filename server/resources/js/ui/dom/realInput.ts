type Pressed = { isTrusted: boolean; key?: string }

const SILENT: ReadonlySet<string | undefined> = new Set([undefined, '', 'Unidentified', 'Process', 'Tab', 'Escape', 'Shift', 'Control', 'Alt', 'Meta', 'CapsLock'])
const BACK = '[data-slot="begun-line"]'

let count = 0

export const isRealPress = ({ isTrusted, key }: Pressed, isKey: boolean): boolean => isTrusted && (!isKey || !SILENT.has(key))

const isBack = (target: EventTarget | null): boolean => target instanceof Element && target.closest(BACK) !== null

export const realInputs = (): number => count

if (typeof document !== 'undefined') {
  document.addEventListener('pointerdown', (event) => void (isRealPress(event, false) && !isBack(event.target) && (count += 1)), true)
  document.addEventListener('keydown', (event) => void (isRealPress(event, true) && !isBack(event.target) && (count += 1)), true)
}

export const isPressedNow = (): boolean => navigator.userActivation?.isActive === true

export const isPressedInFrame = (): boolean => isPressedNow() && document.activeElement instanceof HTMLIFrameElement
