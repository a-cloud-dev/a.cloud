export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}

export async function readText(): Promise<string | null> {
  try {
    return await navigator.clipboard.readText()
  } catch {
    return null
  }
}

export function copyLink(pathOrUrl: string): Promise<boolean> {
  return copyText(new URL(pathOrUrl, location.origin).toString())
}

export function execClipboard(command: 'copy' | 'cut'): boolean {
  return document.execCommand(command)
}

export type ClipboardContent = { text: string; html: string | null }

export async function readClipboard(): Promise<ClipboardContent | null> {
  try {
    const items = await navigator.clipboard.read()
    let text = ''
    let html: string | null = null
    for (const item of items) {
      if (item.types.includes('text/html')) html = await (await item.getType('text/html')).text()
      if (item.types.includes('text/plain')) text = await (await item.getType('text/plain')).text()
    }
    return { text, html }
  } catch {
    try {
      return { text: await navigator.clipboard.readText(), html: null }
    } catch {
      return null
    }
  }
}
