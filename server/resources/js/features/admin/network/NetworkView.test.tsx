import { renderToStaticMarkup } from 'react-dom/server'
import { expect, test } from 'vitest'
import type { NetworkAdminView } from '@/types/api'
import { NetworkView } from './NetworkView'

const NETWORK: NetworkAdminView = {
  currentZone: { id: 'public', label: 'Public', rank: 0 },
  boundByContainer: false,
  zones: [],
  policies: [],
  refused: ['203.0.113.0/24', '2001:db8::/48'],
  roles: ['web'],
  blobBackend: 'local_fs',
  eventBus: 'pg_listen_notify',
}

test('the networks apps never connect to are shown and can be changed', () => {
  const markup = renderToStaticMarkup(<NetworkView network={NETWORK} />)
  expect(markup).toContain('Networks apps never connect to')
  expect(markup).toContain('value="203.0.113.0/24, 2001:db8::/48"')
  expect(markup).toContain('In a container the server cannot recognize them by itself.')
  expect(markup).toContain('Save networks')
})
