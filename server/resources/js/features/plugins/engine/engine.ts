import type { MessageKey } from '@/i18n'
import { isOfManagement } from '@/features/store/light'
import type { ComponentArtifactView, ComponentEngineView, ComponentGrantView, ComponentRequestView, ComponentVersionView } from '@/types/api'

export type Selection = Readonly<Record<string, string>>

export type EnginePlugin = { id: string; name: string; enabled: boolean; versions: ComponentVersionView[] }

export type VersionState = 'active' | 'installed' | 'disabled' | 'untrusted'

export type Change = { kind: 'added' | 'removed' | 'replaced'; plugin: string }

export type Requirement = ComponentRequestView & { plugin: string; digest: string; granted: boolean }

export type Failure = { kind: 'conflict' | 'refused' | 'other'; reason: string | null } | { kind: 'managed'; errors: Readonly<Record<string, string>> }

const CAPABILITIES: ReadonlyMap<string, MessageKey> = new Map<string, MessageKey>([
  ['http', 'admin.engine.cap.http'],
  ['inbound', 'admin.engine.cap.inbound'],
  ['inbound-plain', 'admin.engine.cap.inboundPlain'],
  ['outbound', 'admin.engine.cap.outbound'],
  ['outbound-any', 'admin.engine.cap.outboundAny'],
  ['lookups', 'admin.engine.cap.lookups'],
  ['serve', 'admin.engine.cap.serve'],
  ['service-identity', 'admin.engine.cap.serviceIdentity'],
  ['read-all', 'admin.engine.cap.readAll'],
  ['signing', 'admin.engine.cap.signing'],
  ['own-signing', 'admin.engine.cap.ownSigning'],
  ['acloud:platform/webhooks', 'admin.engine.cap.platformWebhooks'],
  ['acloud:platform/servers', 'admin.engine.cap.platformServers'],
  ['acloud:platform/identity', 'admin.engine.cap.platformIdentity'],
  ['acloud:platform/authorization', 'admin.engine.cap.platformAuthorization'],
  ['acloud:platform/sql', 'admin.engine.cap.platformSql'],
  ['acloud:platform/config', 'admin.engine.cap.platformConfig'],
  ['acloud:platform/events', 'admin.engine.cap.platformEvents'],
  ['acloud:platform/jobs', 'admin.engine.cap.platformJobs'],
  ['acloud:platform/notifications', 'admin.engine.cap.platformNotifications'],
  ['acloud:platform/directory', 'admin.engine.cap.platformDirectory'],
  ['acloud:platform/search', 'admin.engine.cap.platformSearch'],
  ['acloud:platform/live', 'admin.engine.cap.platformLive'],
  ['acloud:platform/blobs', 'admin.engine.cap.platformBlobs'],
  ['acloud:platform/profiles', 'admin.engine.cap.platformProfiles'],
  ['acloud:platform/mail-submission', 'admin.engine.cap.platformMailSubmission'],
  ['acloud:platform/secrets', 'admin.engine.cap.platformSecrets'],
  ['acloud:platform/files', 'admin.engine.cap.platformFiles'],
  ['acloud:platform/http-client', 'admin.engine.cap.platformHttpClient'],
  ['acloud:platform/assistant-tools', 'admin.engine.cap.platformAssistantTools'],
  ['acloud:surface', 'admin.engine.cap.surface'],
  ['acloud:device-store', 'admin.engine.cap.deviceStore'],
])

export const capabilityMessage = (capability: string): MessageKey => CAPABILITIES.get(capability) ?? 'admin.engine.cap.unknown'

export function unknownPermission({ capability, resource }: { capability: string; resource: string | null }): string | null {
  return CAPABILITIES.has(capability) ? null : `${capability} ${resource ?? ''}`.trim()
}

export const shortDigest = (digest: string): string => digest.slice(0, 12)

export function groupPlugins(versions: readonly ComponentVersionView[]): EnginePlugin[] {
  const ids = [...new Set(versions.map((version) => version.plugin))]
  return ids.map((id) => {
    const own = versions.filter((version) => version.plugin === id)
    const latest = own[own.length - 1]
    return { id, name: latest?.name ?? id, enabled: latest?.enabled ?? false, versions: own }
  })
}

export const shownVersion = (plugin: EnginePlugin, active: readonly ComponentArtifactView[]): ComponentVersionView | undefined =>
  plugin.versions.find((version) => active.some((member) => member.plugin === plugin.id && member.digest === version.digest)) ?? plugin.versions.at(-1)

export function versionState(version: ComponentVersionView, active: readonly ComponentArtifactView[]): VersionState {
  if (!version.trusted) return 'untrusted'
  if (!version.enabled) return 'disabled'
  return active.some((member) => member.plugin === version.plugin && member.digest === version.digest) ? 'active' : 'installed'
}

const toSelection = (members: readonly ComponentArtifactView[]): Selection => Object.fromEntries(members.map((member) => [member.plugin, member.digest]))

export const initialSelection = (engine: ComponentEngineView): Selection => toSelection(engine.review?.selection ?? engine.runtime?.active?.order ?? [])

export function select(selection: Selection, plugin: string, digest: string): Selection {
  const others = Object.entries(selection).filter(([id]) => id !== plugin)
  return Object.fromEntries(digest === '' ? others : [...others, [plugin, digest]])
}

export const encodeSelection = (selection: Selection): string =>
  Object.entries(selection)
    .map(([plugin, digest]) => `${plugin}:${digest}`)
    .sort()
    .join(',')

export const matchesReview = (selection: Selection, engine: ComponentEngineView): boolean =>
  engine.review !== null && encodeSelection(selection) === encodeSelection(toSelection(engine.review.selection))

export function changes(active: readonly ComponentArtifactView[], next: readonly ComponentArtifactView[]): Change[] {
  const before = toSelection(active)
  const after = toSelection(next)
  const added = next.filter((member) => before[member.plugin] === undefined)
  const replaced = next.filter((member) => before[member.plugin] !== undefined && before[member.plugin] !== member.digest)
  const removed = active.filter((member) => after[member.plugin] === undefined)
  return [
    ...added.map((member): Change => ({ kind: 'added', plugin: member.plugin })),
    ...replaced.map((member): Change => ({ kind: 'replaced', plugin: member.plugin })),
    ...removed.map((member): Change => ({ kind: 'removed', plugin: member.plugin })),
  ]
}

const coveringGrant = (grants: readonly ComponentGrantView[], plugin: string, request: ComponentRequestView): ComponentGrantView | undefined =>
  grants.find((grant) => grant.plugin === plugin && grant.capability === request.capability && grant.resource === request.resource) ??
  grants.find((grant) => grant.plugin === plugin && grant.capability === request.capability && grant.resource === null)

export function requirements(engine: ComponentEngineView): Requirement[] {
  return (engine.review?.selection ?? []).flatMap((member) => {
    const version = engine.versions.find((found) => found.plugin === member.plugin && found.digest === member.digest)
    return (version?.requests ?? []).map((request) => ({
      ...request,
      plugin: member.plugin,
      digest: member.digest,
      granted: request.supported && coveringGrant(engine.grants, member.plugin, request) !== undefined,
    }))
  })
}

export function failureOf(errors: Readonly<Record<string, string>>): Failure | null {
  if (errors.confirmation !== undefined) return null
  if (isOfManagement(errors)) return { kind: 'managed', errors }
  if (errors.revision !== undefined) return { kind: 'conflict', reason: null }
  if (errors.generation !== undefined) return { kind: 'refused', reason: errors.generation }
  const reason = Object.values(errors)[0]
  return reason === undefined ? null : { kind: 'other', reason }
}
