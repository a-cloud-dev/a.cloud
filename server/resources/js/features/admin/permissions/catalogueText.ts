import type { MessageKey, Translator } from '@/i18n'

export const ACTION_SUMMARIES: Record<string, MessageKey | undefined> = {
  'files.share.link': 'iam.action.files.share.link',
  'iam.manage': 'iam.action.iam.manage',
  'files.node.read': 'iam.action.files.node.read',
  'files.node.update': 'iam.action.files.node.update',
  'files.node.create': 'iam.action.files.node.create',
  'files.node.delete': 'iam.action.files.node.delete',
  'files.node.share': 'iam.action.files.node.share',
  'files.share.federated': 'iam.action.files.share.federated',
}

export const ROLE_SUMMARIES: Record<string, MessageKey | undefined> = {
  'site.user': 'iam.role.site.user',
  'site.admin': 'iam.role.site.admin',
  'files.viewer': 'iam.role.files.viewer',
  'files.editor': 'iam.role.files.editor',
  'files.full': 'iam.role.files.full',
}

export function actionSummary(t: Translator, id: string, fallback: string): string {
  const key = ACTION_SUMMARIES[id]
  return key ? t(key) : fallback
}

export function roleSummary(t: Translator, app: string, name: string, fallback: string): string {
  const key = ROLE_SUMMARIES[`${app}.${name}`]
  return key ? t(key) : fallback
}
