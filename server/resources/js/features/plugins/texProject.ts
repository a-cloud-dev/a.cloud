import type { FileEntry, TexProjectView } from '@/types/api'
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

export async function projectAction(project: TexProjectView, id: number, action: string, payload: unknown) {
  if (!payload || typeof payload !== 'object' || !('path' in payload) || typeof payload.path !== 'string') {
    throw new Error('Invalid project path')
  }
  const path = payload.path
  if (action === 'tex:add') {
    const next = await call<TexProjectView>('post', `/files/${id}/tex-project`, { path })
    const added = next.files.find((file) => file.path === path)
    if (!added || project.files.some((file) => file.path === path)) throw new Error('Could not add file')
    project.files.push(added)
    return { path, text: added.text, canEdit: added.canEdit }
  }
  if (action === 'tex:rename') {
    if (!('nextPath' in payload) || typeof payload.nextPath !== 'string') throw new Error('Invalid target path')
    const nextPath = payload.nextPath
    const next = await call<TexProjectView>('patch', `/files/${id}/tex-project`, { path, nextPath })
    const moved = next.files.find((file) => file.path === nextPath)
    if (!moved) throw new Error('Could not rename file')
    project.files = next.files
    return { path: moved.path, text: moved.text, canEdit: moved.canEdit }
  }
  if (action === 'tex:delete') {
    const next = await call<TexProjectView>('delete', `/files/${id}/tex-project`, { path })
    project.files = next.files
    return { path }
  }
  const file = project.files.find((item) => item.path === path)
  if (action !== 'tex:save' || !file?.canEdit || !('text' in payload) || typeof payload.text !== 'string') {
    throw new Error('Invalid project edit')
  }
  if (file.text !== payload.text) {
    const url = withQuery(`/files/${file.id}/plugin-bytes`, { revision: file.revision })
    const saved = await putBinary<FileEntry>(url, payload.text, 'text/plain; charset=utf-8')
    file.revision = saved.etag
    file.text = payload.text
  }
  return { path }
}
