import type { CodeRequest, ConfirmationMethods, ConfirmationRequest, PasskeyLoginRequest, RecoveryCodes, TotpSetup } from '@/types/api'
import { call, confirmed } from './client'

export const identityApi = {
  beginTotp: () => confirmed(() => call<TotpSetup>('post', '/account/security/totp')),
  confirmTotp: (body: CodeRequest) => call<RecoveryCodes>('put', '/account/security/totp', body),
  regenerateRecovery: () => confirmed(() => call<RecoveryCodes>('post', '/account/security/recovery-codes')),
  confirmationMethods: () => call<ConfirmationMethods>('get', '/account/security/confirm'),
  confirm: (body: ConfirmationRequest) => call<null>('post', '/account/security/confirm', body),
  confirmPasskeyOptions: () => call<unknown>('post', '/account/security/confirm/passkey/options'),
  confirmPasskey: (credential: unknown) => call<null>('post', '/account/security/confirm/passkey', credential),
  registrationOptions: () => confirmed(() => call<unknown>('post', '/account/security/passkeys/options')),
  loginOptions: (body: PasskeyLoginRequest) => call<unknown>('post', '/login/passkey/options', body),
  challengeOptions: () => call<unknown>('post', '/login/challenge/passkey/options'),
}
