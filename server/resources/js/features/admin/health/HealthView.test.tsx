import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import type { HealthCheckView } from '@/types/api'
import { HealthView } from './HealthView'

const checks: HealthCheckView[] = [
  { id: 'database', status: 'ok', facts: [{ key: 'latencyMs', value: '3' }, { key: 'migrationsApplied', value: '60' }, { key: 'migrationsExpected', value: '60' }] },
  { id: 'renderer', status: 'error', facts: [{ key: 'path', value: '/x/acloud-render' }, { key: 'error', value: 'No such file' }] },
  { id: 'outgoing', status: 'warning', facts: [{ key: 'depth', value: '4' }, { key: 'oldestSeconds', value: '7200' }] },
]

describe('the health page', () => {
  it('shows each check with its explanation and a fix for what needs attention', () => {
    const html = renderToStaticMarkup(<HealthView checks={checks} />)
    expect(html).toContain('answers in 3 ms')
    expect(html).toContain('No such file')
    expect(html).toContain('120 minutes')
    expect(html).toContain('2 checks need attention')
    expect(html.match(/How to fix/g)).toHaveLength(2)
  })

  it('says in plain words which app cannot be reached and why', () => {
    const reason = 'scanner: too many plugins with connections are running'
    const down: HealthCheckView = { id: 'connections', status: 'error', facts: [{ key: 'apps', value: '33' }, { key: 'error', value: reason }] }
    const html = renderToStaticMarkup(<HealthView checks={[down]} />)
    expect(html).toContain('Connections to apps')
    expect(html).toContain(reason)
    expect(html).toContain('Switch the app off and on again')
  })
  it('names the app whose port is not for apps and what to do', () => {
    const kept: HealthCheckView = { id: 'appPorts', status: 'error', facts: [{ key: 'error', value: 'Scanner (80)' }] }
    const html = renderToStaticMarkup(<HealthView checks={[kept]} />)
    expect(html).toContain('gives to no app: Scanner (80)')
    expect(html).toContain('Update or remove the app.')
  })

  it('says that apps work when they cannot be prepared once', () => {
    const facts = [{ key: 'error', value: 'the child could not run' }]
    const html = renderToStaticMarkup(<HealthView checks={[{ id: 'compiler', status: 'warning', facts }]} />)
    expect(html).toContain('Apps work, but')
    expect(html).toContain('the child could not run')
    expect(html).toContain('How to fix')
  })

  it('says in one sentence which protection an older kernel lacks', () => {
    const facts = [{ key: 'lacks', value: 'signals' }]
    const html = renderToStaticMarkup(<HealthView checks={[{ id: 'sandbox', status: 'warning', facts }]} />)
    expect(html).toContain('older than 6.12')
    expect(html).toContain('neither read your files nor change what is in them')
    expect(html).toContain('Debian 13')
  })
})
