import latinExtended from '@fontsource-variable/inter/files/inter-latin-ext-wght-normal.woff2?url'
import latinItalic from '@fontsource-variable/inter/files/inter-latin-wght-italic.woff2?url'
import latin from '@fontsource-variable/inter/files/inter-latin-wght-normal.woff2?url'
import { getBytes } from '@/http/bytes'
import type { SurfaceFont } from '@/ui/hooks/surfaceEnvironment'

const EXTENDED = 'U+0100-02AF, U+1E00-1EFF'

const FACES = [
  { url: latin, style: 'normal' },
  { url: latinItalic, style: 'italic' },
  { url: latinExtended, style: 'normal', unicodeRange: EXTENDED },
]

let loaded: Promise<SurfaceFont[]> | null = null

export function surfaceFonts(): Promise<SurfaceFont[]> {
  loaded ??= Promise.all(
    FACES.map(async ({ url, ...face }) => ({ ...face, family: 'Inter', weight: '100 900', bytes: new Uint8Array(await getBytes(url)).buffer })),
  ).catch(() => {
    loaded = null
    return []
  })
  return loaded
}
