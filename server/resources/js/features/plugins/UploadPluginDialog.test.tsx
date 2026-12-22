import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, test, vi } from 'vitest'
import { UploadPluginDialog } from './UploadPluginDialog'

vi.mock('@inertiajs/react', () => ({ usePage: () => ({ url: '/admin/store', props: { locale: 'en' } }) }))

vi.mock('@/ui/Dialog', () => ({
  Dialog: ({ children, actions }: { children?: React.ReactNode; actions?: React.ReactNode }) => (
    <div>
      {children}
      {actions}
    </div>
  ),
}))

describe('UploadPluginDialog', () => {
  test('asks for a package and its signature, never for a key, and starts disabled', () => {
    const html = renderToStaticMarkup(<UploadPluginDialog busy={false} onClose={() => {}} onUpload={() => {}} />)
    expect(html).toContain('accept=".acpkg"')
    expect(html).toContain('accept=".sig"')
    expect(html).toContain('Ed25519 signature (hex)')
    expect(html.toLowerCase()).not.toContain('public key')
    expect(html).toMatch(/<button[^>]*disabled[^>]*>(?:<[^>]+>)*Install/)
  })
})
