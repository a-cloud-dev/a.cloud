export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}

export function copyLink(pathOrUrl: string): Promise<boolean> {
  return copyText(new URL(pathOrUrl, location.origin).toString())
}
