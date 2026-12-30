import type { HealthCheckView, HealthStatus } from '@/types/api'
import type { MessageKey, Translator } from '@/i18n'

type CheckId = 'database' | 'blobs' | 'renderer' | 'extractor' | 'compiler' | 'search' | 'outgoing' | 'servers' | 'connections' | 'appCertificate' | 'appPorts' | 'pluginStorage' | 'sandbox' | 'forwarding' | 'version'
type Part = 'title' | 'ok' | 'warning' | 'error' | 'fix'

const IDS: readonly CheckId[] = ['database', 'blobs', 'renderer', 'extractor', 'compiler', 'search', 'outgoing', 'servers', 'connections', 'appCertificate', 'appPorts', 'pluginStorage', 'sandbox', 'forwarding', 'version']

export function knownId(id: string): CheckId | null {
  return IDS.find((candidate) => candidate === id) ?? null
}

export function messageOf(id: CheckId, part: Part): MessageKey {
  return `admin.health.${id}.${part}`
}

function factOf(check: HealthCheckView, key: string): string {
  return check.facts.find((fact) => fact.key === key)?.value ?? ''
}

function numberOf(check: HealthCheckView, key: string): number {
  const value = Number(factOf(check, key))
  return Number.isFinite(value) ? value : 0
}

type Format = { bytes: (value: number) => string }

function duration(seconds: number, t: Translator): string {
  const days = Math.floor(seconds / 86_400)
  if (days > 0) return t('admin.health.unit.days', { n: days })
  const hours = Math.floor(seconds / 3600)
  if (hours > 0) return t('admin.health.unit.hours', { n: hours })
  return t('admin.health.unit.minutes', { n: Math.floor(seconds / 60) })
}

const LACKS: Record<string, MessageKey> = {
  signals: 'admin.health.sandbox.lacks.signals',
  files: 'admin.health.sandbox.lacks.files',
  refused: 'admin.health.sandbox.lacks.refused',
  missing: 'admin.health.sandbox.lacks.missing',
}

function detailOf(check: HealthCheckView, t: Translator): string {
  const lacks = LACKS[factOf(check, 'lacks')]
  if (lacks) return t(lacks)
  const error = factOf(check, 'error')
  if (error) return error
  const applied = numberOf(check, 'migrationsApplied')
  const expected = numberOf(check, 'migrationsExpected')
  return expected > applied ? `${applied}/${expected}` : ''
}

export function paramsOf(check: HealthCheckView, format: Format, t: Translator): Record<string, string | number> {
  const detail = detailOf(check, t)
  return {
    detail,
    latency: numberOf(check, 'latencyMs'),
    applied: numberOf(check, 'migrationsApplied'),
    free: format.bytes(numberOf(check, 'freeBytes')),
    total: format.bytes(numberOf(check, 'totalBytes')),
    used: `${numberOf(check, 'usedPercent')} %`,
    path: factOf(check, 'path'),
    pending: numberOf(check, 'pending'),
    dead: numberOf(check, 'dead'),
    depth: numberOf(check, 'depth'),
    oldest: Math.floor(numberOf(check, 'oldestSeconds') / 60),
    login: factOf(check, 'login'),
    host: factOf(check, 'host'),
    address: factOf(check, 'address'),
    version: factOf(check, 'version'),
    apps: numberOf(check, 'apps'),
    servers: numberOf(check, 'servers'),
    open: numberOf(check, 'open'),
    accepted: numberOf(check, 'accepted'),
    uptime: duration(numberOf(check, 'uptimeSeconds'), t),
  }
}

export function needsAttention(status: HealthStatus): boolean {
  return status !== 'ok'
}

export const SIGNALS: Record<HealthStatus, 'green' | 'amber' | 'red'> = { ok: 'green', warning: 'amber', error: 'red' }
