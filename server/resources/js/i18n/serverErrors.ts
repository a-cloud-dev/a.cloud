import type { MessageKey, Translator } from '.'

const CODES: Record<string, MessageKey> = {
  required: 'error.code.required',
  email: 'error.code.email',
  max_length: 'error.code.max_length',
  already_exists: 'error.code.already_exists',
  locked: 'error.code.locked',
  name_forbidden: 'error.code.name_forbidden',
  name_invalid: 'error.code.name_invalid',
  username_invalid: 'error.code.username_invalid',
  password_too_short: 'error.code.password_too_short',
  cloud_unreachable: 'error.code.cloud_unreachable',
  password_too_long: 'error.code.password_too_long',
  password_incorrect: 'error.code.password_incorrect',
  password_required: 'error.code.password_required',
  password_throttled: 'error.code.password_throttled',
  credentials_invalid: 'error.code.credentials_invalid',
  password_paused: 'error.code.password_paused',
  login_throttled: 'error.code.login_throttled',
  cannot_delete_self: 'error.code.cannot_delete_self',
  account_receives_files: 'error.code.account_receives_files',
  account_being_deleted: 'error.code.account_being_deleted',
  last_administrator: 'error.code.last_administrator',
  grantee_required: 'error.code.grantee_required',
  quota_exceeded: 'error.code.quota_exceeded',
  too_large: 'error.code.too_large',
  not_found: 'error.code.not_found',
  forbidden: 'error.forbidden',
  unauthorized: 'error.signedOut',
  from_single_sign_on: 'error.code.from_single_sign_on',
  invalid: 'error.code.invalid',
  confirmation_required: 'error.code.confirmation_required',
  confirmation_invalid: 'error.code.confirmation_invalid',
  code_invalid: 'error.code.code_invalid',
  throttled: 'error.code.throttled',
  enroll_first: 'error.code.enroll_first',
  passkey_invalid: 'error.code.passkey_invalid',
  passkey_unavailable: 'error.code.passkey_unavailable',
  not_started: 'error.code.not_started',
  already_enrolled: 'error.code.already_enrolled',
  sso_only: 'error.code.sso_only',
  sso_denied: 'error.code.sso_denied',
  sso_expired: 'error.code.sso_expired',
  sso_provider_error: 'error.code.sso_provider_error',
  sso_untrusted: 'error.code.sso_untrusted',
  sso_misconfigured: 'error.code.sso_misconfigured',
  sso_link_required: 'error.code.sso_link_required',
  sso_account_disabled: 'error.code.sso_account_disabled',
  sso_domain_not_allowed: 'error.code.sso_domain_not_allowed',
  sso_group_not_allowed: 'error.code.sso_group_not_allowed',
  sso_no_account: 'error.code.sso_no_account',
  sso_email_unverified: 'error.code.sso_email_unverified',
  zones_unknown: 'error.code.zones_unknown',
  zones_lock_out: 'error.code.zones_lock_out',
  issuer_refused: 'error.code.issuer_refused',
  issuer_unreachable: 'error.code.issuer_unreachable',
  registry_token_needed: 'error.code.registry_token_needed',
  registry_token_refused: 'error.code.registry_token_refused',
  registry_token_forbidden: 'error.code.registry_token_forbidden',
  registry_token_unseen: 'error.code.registry_token_unseen',
  registry_token_invalid: 'error.code.registry_token_invalid',
  registry_token_unencrypted: 'error.code.registry_token_unencrypted',
  registry_token_unreadable: 'error.code.registry_token_unreadable',
  registry_index_older: 'error.code.registry_index_older',
  registry_index_future: 'error.code.registry_index_future',
  registry_index_undated: 'error.code.registry_index_undated',
  registry_restored: 'error.code.registry_restored',
}

const CODE_SHAPE = /^([a-z]+(?:_[a-z]+)*)(?::(\d+))?$/

export function serverError(t: Translator, raw: string | null | undefined): string | null {
  if (raw === null || raw === undefined || raw === '') return null
  const match = CODE_SHAPE.exec(raw)
  if (!match) return raw
  const key = CODES[match[1] ?? '']
  if (!key) return t('error.generic')
  return t(key, { n: Number(match[2] ?? 0) })
}

export function shownErrors(errors: Readonly<Record<string, string>>): [string, string][] {
  return Object.entries(errors).filter(([, code]) => code !== 'confirmation_required')
}

function codeOf(failure: unknown): string | null {
  if (typeof failure !== 'object' || failure === null || !('code' in failure)) return null
  return typeof failure.code === 'string' ? failure.code : null
}

export function saysSignedOut(failure: unknown): boolean {
  return codeOf(failure) === 'unauthorized'
}

export function wasDropped(failure: unknown): boolean {
  return failure instanceof DOMException && failure.name === 'AbortError'
}

export function failureText(t: Translator, failure: unknown): string {
  return serverError(t, codeOf(failure)) ?? t('error.generic')
}
