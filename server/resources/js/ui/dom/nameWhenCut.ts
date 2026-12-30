export function nameWhenCut(element: HTMLElement, name: string): void {
  if (element.scrollWidth > element.clientWidth) element.setAttribute('title', name)
  else element.removeAttribute('title')
}
