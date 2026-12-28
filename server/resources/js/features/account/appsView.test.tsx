import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import { NoticesCard } from '@/features/security'
import { AppsView } from './AppsView'

vi.mock('@inertiajs/react', () => ({ Head: () => null, usePage: () => ({ props: {}, url: '/account/apps' }), router: {}, Link: 'a' }))

const mail = { id: 'mail', name: 'Mail' }
const token = { id: 1, name: 'Phone', createdAt: 1, lastUsedAt: null, lastIp: null, app: mail }

test('a password is for everything that syncs or for one app, and the list says which', () => {
  const html = renderToStaticMarkup(<AppsView tokens={[token]} apps={[mail]} chosen={null} address="https://cloud.example.com" />)

  expect(html).toContain('Everything that syncs')
  expect(html).toContain('Only for Mail')
})

test('the app of the notice is chosen, and without such apps there is nothing to choose', () => {
  expect(renderToStaticMarkup(<AppsView tokens={[]} apps={[mail]} chosen="mail" address="https://cloud.example.com" />)).toContain('Opens only this app, nothing else in your account.')
  expect(renderToStaticMarkup(<AppsView tokens={[]} apps={[]} chosen={null} address="https://cloud.example.com" />)).not.toContain('Everything that syncs')
})

test('the notice names the app and leads to its password', () => {
  const notice = { id: 1, kind: 'app_password_needed', message: '', details: { app: 'mail', en: 'Mail', de: 'Post' }, createdAt: 1, isRead: false }
  const html = renderToStaticMarkup(<NoticesCard notices={[notice]} />)

  expect(html).toContain('Mail needs its own password')
  expect(html).toContain('Create password')
})
