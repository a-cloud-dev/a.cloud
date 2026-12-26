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

  it('says that apps work when they cannot be prepared once', () => {
    const facts = [{ key: 'error', value: 'the child could not run' }]
    const html = renderToStaticMarkup(<HealthView checks={[{ id: 'compiler', status: 'warning', facts }]} />)
    expect(html).toContain('Apps work, but')
    expect(html).toContain('the child could not run')
    expect(html).toContain('How to fix')
  })
})
