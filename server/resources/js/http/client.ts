import { http } from '@inertiajs/react'
import { HttpCancelledError, HttpResponseError } from '@inertiajs/core'
import type { SearchSettings, UpdateSearchEmbeddings, CreateAgentTokenRequest, CreatedAgentToken, DeletionPlanView, ApiError, FileEntry, FileList, FileVersion, FolderView, ShareTargets, ShareView, CreateShareRequest, UpdateShareRequest, CreatedAppToken, CreateAppTokenRequest, MailDomainView, MailDomainSetup, MailDnsCheckView, IamRuleRequest, IamRuleView, IamAccessCheckRequest, IamAccessCheckView, IamWhoCanRequest, IamWhoCanEntry, IamWhatCanView, ImportUsersRequest, ImportUsersResult, CreateInvitationRequest, CreatedInvitation, ChooseFileRequest, ChooseNewFolderRequest } from '@/types/api'
import { withQuery } from './url'
import { CONFIRMATION_REQUIRED, askConfirmation } from './confirmation'

export class HttpFailure extends Error {
  readonly status: number
  readonly code: string
  readonly field: string | null

  constructor(status: number, code: string, message: string, field: string | null = null) {
    super(message)
    this.status = status
    this.code = code
    this.field = field
  }
}

type Method = 'get' | 'post' | 'put' | 'patch' | 'delete'

function failureOf(cause: unknown): HttpFailure {
  if (cause instanceof HttpResponseError) {
    const body = typeof cause.response.data === 'string' ? safeParse(cause.response.data) : {}
    return new HttpFailure(cause.response.status, body.code ?? 'http_error', body.message ?? `HTTP ${cause.response.status}`, body.field ?? null)
  }
  return new HttpFailure(0, 'network', 'Network error')
}

function safeParse(text: string): Partial<ApiError> {
  try {
    return JSON.parse(text)
  } catch {
    return {}
  }
}

export async function call<TResponse>(method: Method, url: string, body?: unknown, signal?: AbortSignal, headers?: Record<string, string>): Promise<TResponse> {
  try {
    const response = await http.getClient().request({
      method,
      url,
      data: body,
      headers: { Accept: 'application/json', ...headers },
      signal,
    })
    if (response.status === 204 || response.data === '') return JSON.parse('null')
    return JSON.parse(response.data)
  } catch (cause) {
    if (cause instanceof HttpCancelledError) throw new DOMException('aborted', 'AbortError')
    throw failureOf(cause)
  }
}

export async function fetchText(url: string, signal?: AbortSignal): Promise<string> {
  try {
    const response = await http.getClient().request({
      method: 'get',
      url,
      headers: { Accept: 'text/markdown, text/plain' },
      signal,
    })
    return typeof response.data === 'string' ? response.data : ''
  } catch (cause) {
    if (cause instanceof HttpCancelledError) throw new DOMException('aborted', 'AbortError')
    throw failureOf(cause)
  }
}

export const httpApi = {
  entry: (id: number) => call<FileEntry>('get', `/files/${id}`),
  suggest: (q: string, signal?: AbortSignal) => call<FileList>('get', withQuery('/files/suggest', { q }), undefined, signal),
  pickable: (q: string, kind: 'file' | 'folder' | 'both', accept: string) => call<FileList>('get', withQuery('/files/suggest', { q, kind, accept }), undefined),
  children: (id: number) => call<FolderView>('get', `/files/folders/${id}/children`),
  versions: (id: number) => call<FileVersion[]>('get', `/files/${id}/versions`),
  givenFile: (plugin: string, id: number) => call<FileEntry>('get', `/account/app-files/${plugin}/${id}`),
  renameGivenFile: (plugin: string, id: number, name: string) => call<void>('post', `/account/app-files/${plugin}/${id}/name`, { name }),
  restoreGivenVersion: (plugin: string, id: number, version: number) => call<void>('post', `/account/app-files/${plugin}/${id}/versions/${version}`, {}),
  shares: (id: number) => call<ShareView[]>('get', `/files/${id}/shares`),
  createShare: (id: number, body: CreateShareRequest) => call<ShareView>('post', `/files/${id}/shares`, body),
  updateShare: (id: number, body: UpdateShareRequest) => call<ShareView>('put', `/shares/${id}`, body),
  deleteShare: (id: number) => call<void>('delete', `/shares/${id}`),
  shareTargets: (q: string, signal?: AbortSignal) => call<ShareTargets>('get', withQuery('/share-targets', { q }), undefined, signal),
  deletionPlan: (id: number) => call<DeletionPlanView>('get', `/admin/users/${id}/deletion`),
  createAgentToken: (body: CreateAgentTokenRequest) => confirmed(() => call<CreatedAgentToken>('post', '/account/agents', body)),
  addMailDomain: (name: string) => call<MailDomainView>('post', '/admin/mail/domains', { name }),
  setMailDomainEnabled: (id: number, isEnabled: boolean) => call<MailDomainView>('put', `/admin/mail/domains/${id}`, { isEnabled }),
  removeMailDomain: (id: number) => call<void>('delete', `/admin/mail/domains/${id}`),
  generateDkim: (id: number) => call<MailDomainSetup>('post', `/admin/mail/domains/${id}/dkim`),
  removeDkim: (id: number) => call<void>('delete', `/admin/mail/domains/${id}/dkim`),
  mailRecords: (id: number) => call<MailDomainSetup>('get', `/admin/mail/domains/${id}/records`),
  checkMailDns: (id: number) => call<MailDnsCheckView[]>('get', `/admin/mail/domains/${id}/check`),
  startSearchBackfill: () => call<SearchSettings>('post', '/admin/search/backfill'),
  importUsers: (body: ImportUsersRequest) => call<ImportUsersResult>('post', '/admin/users/import', body),
  createInvitation: (body: CreateInvitationRequest) => call<CreatedInvitation>('post', '/admin/invitations', body),
  updateSearchSettings: (body: UpdateSearchEmbeddings) => call<SearchSettings>('put', '/admin/search/settings', body),
  createIamRule: (body: IamRuleRequest) => call<IamRuleView>('post', '/admin/iam/rules', body),
  updateIamRule: (id: number, body: IamRuleRequest) => call<IamRuleView>('put', `/admin/iam/rules/${id}`, body),
  checkAccess: (body: IamAccessCheckRequest) => call<IamAccessCheckView>('post', '/admin/iam/check', body),
  whoCan: (body: IamWhoCanRequest) => call<IamWhoCanEntry[]>('post', '/admin/iam/who-can', body),
  accessOf: (userId: number) => call<IamWhatCanView>('get', `/admin/iam/users/${userId}/access`),
  chooseFile: (plugin: string, body: ChooseFileRequest) => call<void>('post', `/apps/${plugin}/choices`, body),
  chooseNewFolder: (plugin: string, body: ChooseNewFolderRequest) => call<FileEntry>('post', `/apps/${plugin}/choices/folders`, body),
  createToken: (body: CreateAppTokenRequest) => confirmed(() => call<CreatedAppToken>('post', '/account/apps', body)),
}

export function confirmed<T>(run: () => Promise<T>): Promise<T> {
  return run().catch((cause: unknown) => {
    if (!(cause instanceof HttpFailure) || cause.code !== CONFIRMATION_REQUIRED) throw cause
    return new Promise<T>((resolve, reject) => askConfirmation(() => void run().then(resolve, reject)))
  })
}
