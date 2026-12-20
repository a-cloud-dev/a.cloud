type Query = Record<string, string | number | boolean | undefined | null>

export function withQuery(path: string, query?: Query): string {
  if (!query) return path
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== null && value !== '') params.set(key, String(value))
  }
  const text = params.toString()
  return text ? `${path}?${text}` : path
}

export const urls = {
  designEditor: (id: number) => `/files/${id}/edit/design`,
  content: (id: number, download = false) => withQuery(`/files/${id}/content`, { download: download ? 1 : undefined }),
  thumbnail: (entry: { id: number; etag: string }, size: 256 | 1024 = 256) =>
    withQuery(`/files/${entry.id}/thumbnail`, { size, v: entry.etag }),
  publicContent: (token: string, id: number, download = false) =>
    withQuery(`/s/${encodeURIComponent(token)}/files/${id}/content`, { download: download ? 1 : undefined }),
  publicThumbnail: (token: string, entry: { id: number; etag: string }, size: 256 | 1024 = 256) =>
    withQuery(`/s/${encodeURIComponent(token)}/files/${entry.id}/thumbnail`, { size, v: entry.etag }),
  folder: (id: number | null) => (id === null ? '/files' : `/files/folders/${id}`),
}
