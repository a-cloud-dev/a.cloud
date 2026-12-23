import { describe, expect, test, vi } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import type { AdminServerView } from '@/types/api'
import { AppServers } from './AppServers'
import { isEntered, problemOf } from './serverState'

vi.mock('@inertiajs/react', () => ({ router: {}, useForm: () => ({ data: {} }), usePage: () => ({ props: {}, url: '/admin' }), Link: 'a' }))

const server = (reach: AdminServerView['reach'], inNetwork: boolean): AdminServerView => ({ host: `${reach}.example.org`, port: 443, inNetwork, hasOwnAuthority: false, addresses: [], reach })

function drawn(entries: AdminServerView[]) {
  return renderToStaticMarkup(<AppServers id="tracker" needs={[{ name: 'requests', many: true, why: 'Reads and changes issues', entries }]} />)
}

describe('the servers an administrator entered', () => {
  test.each([
    ['internet', false, null],
    ['own-network', true, null],
    ['own-network', false, 'refused'],
    ['never', true, 'never'],
    ['unresolved', false, 'unresolved'],
  ] as const)('%s with the switch %s has the problem %s', (reach, inNetwork, problem) => {
    expect(problemOf(server(reach, inNetwork))).toBe(problem)
  })

  test('the reason of the app stands once above the list', () => {
    const page = drawn([server('internet', false), server('own-network', true)])
    expect(page.match(/>Reads and changes issues</g)).toHaveLength(1)
    expect(page).not.toContain('Cannot connect')
    expect(page).not.toContain('Allow in my network')
  })

  test('only a refused private address offers to allow it', () => {
    expect(drawn([server('own-network', false)])).toContain('Allow in my network')
    expect(drawn([server('never', false)])).not.toContain('Allow in my network')
  })

  test('with no server yet the page offers to add one', () => {
    const page = drawn([])
    expect(page).toContain('No server yet')
    expect(page).toContain('Add server')
  })

  test('the tick of my network is shown wherever it is set', () => {
    expect(drawn([server('internet', true)])).toContain('In my network')
    expect(drawn([server('unresolved', true)])).toContain('In my network')
    expect(drawn([server('internet', false)])).not.toContain('In my network')
  })

  test('a name and port entered before are refused', () => {
    const entries = [server('internet', false)]
    expect(isEntered(entries, 'internet.example.org', '443')).toBe(true)
    expect(isEntered(entries, ' internet.example.org ', '443')).toBe(true)
    expect(isEntered(entries, 'internet.example.org', '8443')).toBe(false)
  })
})
