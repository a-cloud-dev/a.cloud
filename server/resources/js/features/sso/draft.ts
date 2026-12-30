import type { ProviderRequest, ProviderView } from '@/types/api'

export type ProviderDraft = Omit<ProviderRequest, 'allowedDomains' | 'allowedGroups' | 'adminValues'> & {
  allowedDomains: string
  allowedGroups: string
  adminValues: string
}

const split = (text: string): string[] =>
  text
    .split(',')
    .map((part) => part.trim())
    .filter((part) => part !== '')

export const emptyDraft: ProviderDraft = {
  slug: '',
  label: '',
  issuer: '',
  clientId: '',
  clientSecret: '',
  clearSecret: false,
  scopes: 'openid profile email',
  isEnabled: true,
  autoCreate: false,
  linkByVerifiedEmail: false,
  allowedDomains: '',
  allowedGroups: '',
  claimUsername: 'preferred_username',
  claimDisplayName: 'name',
  claimEmail: 'email',
  claimQuota: null,
  claimGroups: null,
  claimAdmin: null,
  claimTitle: null,
  claimDepartment: null,
  adminValues: '',
  syncGroups: false,
  providerHandlesSecondFactor: false,
}

export function draftOf(provider: ProviderView): ProviderDraft {
  return {
    ...provider,
    clientSecret: '',
    clearSecret: false,
    allowedDomains: provider.allowedDomains.join(', '),
    allowedGroups: provider.allowedGroups.join(', '),
    adminValues: provider.adminValues.join(', '),
  }
}

export function requestOf(draft: ProviderDraft): ProviderRequest {
  const blank = (value: string | null) => (value === null || value.trim() === '' ? null : value.trim())
  return {
    ...draft,
    clientSecret: blank(draft.clientSecret),
    claimQuota: blank(draft.claimQuota),
    claimGroups: blank(draft.claimGroups),
    claimAdmin: blank(draft.claimAdmin),
    claimTitle: blank(draft.claimTitle),
    claimDepartment: blank(draft.claimDepartment),
    allowedDomains: split(draft.allowedDomains),
    allowedGroups: split(draft.allowedGroups),
    adminValues: split(draft.adminValues),
  }
}
