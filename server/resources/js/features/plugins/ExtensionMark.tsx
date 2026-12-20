import type { PluginCatalogItemView } from '@/types/api'
import docsEditor from './extension-marks/docs-editor.svg'
import forms from './extension-marks/forms.svg'
import githubProjects from './extension-marks/github-projects.svg'
import diagrams from './extension-marks/diagrams.svg'
import markdownPro from './extension-marks/markdown-pro.svg'
import paperlessNgx from './extension-marks/paperless-ngx.svg'
import pdfEditor from './extension-marks/pdf-editor.svg'
import projects from './extension-marks/projects.svg'
import references from './extension-marks/references.svg'
import sheetsEditor from './extension-marks/sheets-editor.svg'
import slidesEditor from './extension-marks/slides-editor.svg'
import tex from './extension-marks/tex.svg'
import wiki from './extension-marks/wiki.svg'

const officialMarks = new Map<string, string>([
  ['docs-editor', docsEditor],
  ['forms', forms],
  ['github-projects', githubProjects],
  ['diagrams', diagrams],
  ['markdown-pro', markdownPro],
  ['paperless-ngx', paperlessNgx],
  ['pdf-editor', pdfEditor],
  ['projects', projects],
  ['references', references],
  ['sheets-editor', sheetsEditor],
  ['slides-editor', slidesEditor],
  ['tex', tex],
  ['wiki', wiki],
])

type Item = Pick<PluginCatalogItemView, 'id' | 'iconUrl' | 'registryId'>

export function extensionMarkUrl({ id, iconUrl, registryId }: Item): string | null {
  return (registryId === 'official' ? officialMarks.get(id) : undefined) ?? iconUrl
}

export function ExtensionMark({ item, size = 32 }: { item: Item; size?: number }) {
  const src = extensionMarkUrl(item)
  return src ? <img src={src} alt="" width={size} height={size} className="block shrink-0 object-contain" /> : null
}
