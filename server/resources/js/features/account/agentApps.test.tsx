import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test, vi } from 'vitest'
import { AgentApps } from './AgentApps'

vi.mock('@inertiajs/react', () => ({ usePage: () => ({ props: {}, url: '/account/agents' }), router: {}, Link: 'a' }))

const apps = [
  { id: 'wiki', name: 'Wiki', logo: null, canWrite: true, readsAll: false },
  { id: 'clock', name: 'Clock', logo: null, canWrite: false, readsAll: false },
]

test('each app is chosen for itself, none at first, and says it is not limited to folders', () => {
  const html = renderToStaticMarkup(<AgentApps apps={apps} chosen={[]} canWrite onChange={() => undefined} />)

  expect(html).toContain('These apps are not limited to the folders above.')
  expect(html).toContain('Wiki')
  expect(html.match(/May read/g)).toHaveLength(2)
  expect(html.match(/May also change/g)).toHaveLength(1)
  expect(html).not.toContain('checked=""')
})

test('nothing is shown when no app offers tools', () => {
  expect(renderToStaticMarkup(<AgentApps apps={[]} chosen={[]} canWrite onChange={() => undefined} />)).toBe('')
})
