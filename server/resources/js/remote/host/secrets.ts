import type { Tree } from '@a-cloud/ui/check'
import type { Json } from '@a-cloud/ui/protocol'

const LEAST = 4
const HIDDEN = '\u2026'

export const secretsIn = ({ nodes }: Tree): readonly string[] => [...nodes.values()].flatMap((node) => (node.type === 'TextField' && node.props.secret && node.props.value.length >= LEAST ? [node.props.value] : []))

export const hushed = (text: string, secrets: readonly string[]): string => secrets.reduce((said, secret) => said.replaceAll(secret, HIDDEN), text)

export function withoutSecrets(value: Json, secrets: readonly string[]): Json {
  if (secrets.length === 0) return value
  if (typeof value === 'string') return secrets.some((secret) => value.includes(secret)) ? '' : value
  if (Array.isArray(value)) return value.map((part) => withoutSecrets(part, secrets))
  if (typeof value !== 'object' || value === null) return value
  return Object.fromEntries(Object.entries(value).map(([key, part]) => [key, withoutSecrets(part, secrets)]))
}
