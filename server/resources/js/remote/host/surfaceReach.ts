import { focusFrame, offerFocus, openOutside, saveBytes, saveToDevice, wasClickedIn, whenClickedIn } from '@/ui/dom/frameReach'

type Reached = { frame: () => HTMLIFrameElement | null; focused: () => void; fileUrl: (name: string) => string; open: (address: string) => boolean }

export const UNASKED = 'only right after a click or key press in the surface'

export function surfaceReach({ frame, focused, fileUrl, open }: Reached) {
  const clicked = () => {
    const shown = frame()
    if (!shown || !wasClickedIn(shown)) throw new Error(UNASKED)
  }
  return {
    clickArrived: async () => {
      const shown = frame()
      return shown !== null && (await whenClickedIn(shown))
    },
    isFocused: () => frame() !== null && document.activeElement === frame(),
    focus: () => {
      const shown = frame()
      if (shown) focusFrame(shown, focused)
    },
    offer: () => {
      const shown = frame()
      if (shown) offerFocus(shown, focused)
    },
    open: async (address: string) => {
      clicked()
      if (!open(address)) openOutside(address)
    },
    download: async (name: string, blob?: Blob) => {
      const url = blob ? null : fileUrl(name)
      clicked()
      if (blob) saveBytes(blob, name)
      else if (url !== null) saveToDevice(url)
    },
  }
}
