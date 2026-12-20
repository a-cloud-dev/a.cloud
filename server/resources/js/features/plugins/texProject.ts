import type {
  AiChatResponse,
  FileComment,
  FileEntry,
  FileVersion,
  TexCollaborator,
  TexCompileResponse,
  TexPresenceResponse,
  TexProjectView,
} from '@/types/api'
import { getBytes } from '@/http/bytes'
import { call } from '@/http/client'
import { withQuery } from '@/http/url'
import { putBinary } from '@/http/xsrf'

export function projectPayload(project: TexProjectView, id: number) {
  const active = project.files.find((file) => file.id === id)
  if (!active || !project.files.some((file) => file.path === 'main.tex')) return undefined
  return {
    name: project.name,
    active: active.path,
    files: project.files.map(({ path, text, canEdit }) => ({ path, text, canEdit })),
  }
}

export type TexActionContext = {
  project: TexProjectView | null
  fileId: number
  fileName: string
  aiEnabled: boolean
  onCollaborators?: (collaborators: TexCollaborator[]) => void
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function recordOf(value: unknown): Record<string, unknown> {
  return isRecord(value) ? value : {}
}

function resolveFileId(ctx: TexActionContext, path?: string): number {
  if (path && ctx.project) {
    const match = ctx.project.files.find((file) => file.path === path)
    if (match) return match.id
  }
  return ctx.fileId
}

async function handleCollabAction(ctx: TexActionContext, action: string, data: Record<string, unknown>) {
  const path = typeof data.path === 'string' ? data.path : undefined
  const targetId = resolveFileId(ctx, path)

  if (action === 'tex:compile') {
    return call<TexCompileResponse>('post', `/files/${ctx.fileId}/tex-project/compile`, data)
  }

  if (action === 'tex:presence') {
    if (!ctx.project) return { collaborators: [], changedPaths: [] }
    const activePath = typeof data.activePath === 'string' ? data.activePath : 'main.tex'
    const line = typeof data.line === 'number' && Number.isFinite(data.line) ? Math.max(1, Math.floor(data.line)) : 1
    const res = await call<TexPresenceResponse>('post', `/files/${ctx.fileId}/tex-project/presence`, {
      activePath,
      line,
    })
    ctx.onCollaborators?.(res.collaborators)
    const known = new Map(ctx.project.files.map((file) => [file.path, file.revision]))
    const changedPaths = res.revisions
      .filter((rev) => known.get(rev.path) !== rev.revision)
      .map((rev) => rev.path)
    return { collaborators: res.collaborators, changedPaths }
  }

  if (action === 'tex:reload') {
    if (!ctx.project) return null
    const fresh = await call<TexProjectView>('get', `/files/${ctx.fileId}/tex-project`)
    ctx.project.files = fresh.files
    return {
      files: fresh.files.map(({ path: p, text, canEdit }) => ({ path: p, text, canEdit })),
    }
  }

  if (action === 'tex:comments.list') {
    return call<FileComment[]>('get', `/files/${targetId}/comments`)
  }
  if (action === 'tex:comments.add') {
    const body = typeof data.body === 'string' ? data.body.trim() : ''
    if (!body) throw new Error('Comment body required')
    return call<FileComment>('post', `/files/${targetId}/comments`, { body })
  }
  if (action === 'tex:comments.delete') {
    const commentId = typeof data.commentId === 'number' ? data.commentId : 0
    if (!commentId) throw new Error('Comment id required')
    await call('delete', `/files/${targetId}/comments/${commentId}`)
    return { ok: true }
  }

  if (action === 'tex:versions.list') {
    return call<FileVersion[]>('get', `/files/${targetId}/versions`)
  }
  if (action === 'tex:versions.content') {
    const versionId = typeof data.versionId === 'number' ? data.versionId : 0
    if (!versionId) throw new Error('Version id required')
    const bytes = await getBytes(`/versions/${versionId}/content`)
    return { text: new TextDecoder('utf-8').decode(bytes) }
  }
  if (action === 'tex:versions.restore') {
    const versionId = typeof data.versionId === 'number' ? data.versionId : 0
    if (!versionId) throw new Error('Version id required')
    await call('post', `/versions/${versionId}/restore`)
    if (ctx.project) {
      const fresh = await call<TexProjectView>('get', `/files/${ctx.fileId}/tex-project`)
      ctx.project.files = fresh.files
      const restored = fresh.files.find((file) => file.id === targetId)
      return { path: restored?.path ?? path ?? 'main.tex', text: restored?.text ?? '' }
    }
    const bytes = await getBytes(`/files/${targetId}/content`)
    return { path: path ?? ctx.fileName, text: new TextDecoder('utf-8').decode(bytes) }
  }

  if (action === 'tex:ai') {
    if (!ctx.aiEnabled) throw new Error('AI assistant is not enabled')
    const prompt = typeof data.prompt === 'string' ? data.prompt.trim() : ''
    const history = Array.isArray(data.messages) ? data.messages : [{ role: 'user', content: prompt }]
    const response = await call<AiChatResponse>('post', '/ai/chat', {
      messages: history,
      context: {
        app: 'tex',
        path: `/files/${targetId}/edit/tex`,
        title: ctx.project ? `${ctx.project.name} (${path ?? 'main.tex'})` : ctx.fileName,
        fileId: targetId,
        fileKind: 'tex',
      },
    })
    return { reply: response.reply }
  }

  return undefined
}

export async function projectAction(ctx: TexActionContext, action: string, payload: unknown) {
  const data = recordOf(payload)
  const collabResult = await handleCollabAction(ctx, action, data)
  if (collabResult !== undefined) return collabResult

  if (!ctx.project || typeof data.path !== 'string') {
    throw new Error('Invalid project path')
  }
  const path = data.path
  if (action === 'tex:add') {
    const text = typeof data.text === 'string' ? data.text : undefined
    const next = await call<TexProjectView>('post', `/files/${ctx.fileId}/tex-project`, text !== undefined ? { path, text } : { path })
    const added = next.files.find((file) => file.path === path)
    if (!added || ctx.project.files.some((file) => file.path === path)) throw new Error('Could not add file')
    ctx.project.files.push(added)
    return { path, text: added.text, canEdit: added.canEdit }
  }
  if (action === 'tex:rename') {
    if (typeof data.nextPath !== 'string') throw new Error('Invalid target path')
    const nextPath = data.nextPath
    const next = await call<TexProjectView>('patch', `/files/${ctx.fileId}/tex-project`, { path, nextPath })
    const moved = next.files.find((file) => file.path === nextPath)
    if (!moved) throw new Error('Could not rename file')
    ctx.project.files = next.files
    return { path: moved.path, text: moved.text, canEdit: moved.canEdit }
  }
  if (action === 'tex:delete') {
    const next = await call<TexProjectView>('delete', `/files/${ctx.fileId}/tex-project`, { path })
    ctx.project.files = next.files
    return { path }
  }
  const file = ctx.project.files.find((item) => item.path === path)
  if (action !== 'tex:save' || !file?.canEdit || typeof data.text !== 'string') {
    throw new Error('Invalid project edit')
  }
  if (file.text !== data.text) {
    const url = withQuery(`/files/${file.id}/plugin-bytes`, { revision: file.revision })
    const saved = await putBinary<FileEntry>(url, data.text, 'text/plain; charset=utf-8')
    file.revision = saved.etag
    file.text = data.text
  }
  return { path }
}
