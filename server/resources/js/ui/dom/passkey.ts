import type { FormDataConvertible } from '@inertiajs/core'

type Record_ = Record<string, unknown>
type Wire = Record<string, FormDataConvertible>

const isRecord = (value: unknown): value is Record_ => typeof value === 'object' && value !== null && !Array.isArray(value)

const toBuffer = (text: string): Uint8Array => {
  const padded = text
    .replace(/-/g, '+')
    .replace(/_/g, '/')
    .padEnd(Math.ceil(text.length / 4) * 4, '=')
  return Uint8Array.from(atob(padded), (character) => character.charCodeAt(0))
}

const toText = (buffer: ArrayBuffer | null | undefined): string | null => {
  if (!buffer) return null
  let binary = ''
  for (const byte of new Uint8Array(buffer)) binary += String.fromCharCode(byte)
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

const decodeId = (value: unknown): Record_ => {
  if (!isRecord(value) || typeof value.id !== 'string') return {}
  return { ...value, id: toBuffer(value.id) }
}

function publicKeyOf(options: unknown): Record_ {
  if (!isRecord(options) || !isRecord(options.publicKey)) throw new Error('invalid options')
  const key = options.publicKey
  const decoded: Record_ = { ...key }
  if (typeof key.challenge === 'string') decoded.challenge = toBuffer(key.challenge)
  if (isRecord(key.user)) decoded.user = decodeId(key.user)
  if (Array.isArray(key.excludeCredentials)) decoded.excludeCredentials = key.excludeCredentials.map(decodeId)
  if (Array.isArray(key.allowCredentials)) decoded.allowCredentials = key.allowCredentials.map(decodeId)
  return decoded
}

const isCreation = (value: unknown): value is PublicKeyCredentialCreationOptions =>
  isRecord(value) &&
  value.challenge instanceof Uint8Array &&
  isRecord(value.rp) &&
  isRecord(value.user) &&
  Array.isArray(value.pubKeyCredParams)

const isRequest = (value: unknown): value is PublicKeyCredentialRequestOptions => isRecord(value) && value.challenge instanceof Uint8Array

function creationOptions(options: unknown): PublicKeyCredentialCreationOptions {
  const key = publicKeyOf(options)
  if (!isCreation(key)) throw new Error('invalid options')
  return key
}

function requestOptions(options: unknown): PublicKeyCredentialRequestOptions {
  const key = publicKeyOf(options)
  if (!isRequest(key)) throw new Error('invalid options')
  return key
}

export async function createPasskey(options: unknown): Promise<Wire> {
  const created = await navigator.credentials.create({ publicKey: creationOptions(options) })
  if (!(created instanceof PublicKeyCredential) || !(created.response instanceof AuthenticatorAttestationResponse)) {
    throw new Error('no credential')
  }
  return {
    id: created.id,
    rawId: toText(created.rawId),
    type: created.type,
    extensions: {},
    response: {
      attestationObject: toText(created.response.attestationObject),
      clientDataJSON: toText(created.response.clientDataJSON),
      transports: created.response.getTransports(),
    },
  }
}

export async function getPasskey(options: unknown): Promise<Wire> {
  const got = await navigator.credentials.get({ publicKey: requestOptions(options) })
  if (!(got instanceof PublicKeyCredential) || !(got.response instanceof AuthenticatorAssertionResponse)) {
    throw new Error('no credential')
  }
  return {
    id: got.id,
    rawId: toText(got.rawId),
    type: got.type,
    extensions: {},
    response: {
      authenticatorData: toText(got.response.authenticatorData),
      clientDataJSON: toText(got.response.clientDataJSON),
      signature: toText(got.response.signature),
      userHandle: toText(got.response.userHandle),
    },
  }
}
