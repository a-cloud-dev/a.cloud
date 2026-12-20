import { hasMessage, translatorFor, useT, type Locale, type MessageKey, type Translator } from '@/i18n'
import type { EditorLabels } from '@/ui/editor/labels'

function isKey(key: string): key is MessageKey {
  return hasMessage(key)
}

function slug(name: string): string {
  return name.replace(/[^A-Za-z0-9]/g, '') || 'general'
}

export function useEditorLabels(): EditorLabels {
  return editorLabels(useT())
}

export function labelsFor(locale: Locale): EditorLabels {
  return editorLabels(translatorFor(locale))
}

function editorLabels(t: Translator): EditorLabels {
  const lookup = (key: string, fallback: string) => (isKey(key) ? t(key) : fallback)
  return {
    menus: t('editor.menus'),
    quickAccess: t('editor.quickAccess'),
    formatting: t('editor.formatting'),
    paletteTitle: t('editor.palette.title'),
    palettePlaceholder: t('editor.palette.placeholder'),
    paletteEmpty: t('editor.palette.empty'),
    paletteOpen: t('editor.palette.open'),
    sidePanel: t('editor.sidePanel'),
    close: t('common.close'),
    pageNavigation: t('office.pdf.pages'),
    zoom: t('editor.zoom'),
    zoomIn: t('editor.zoomIn'),
    zoomOut: t('editor.zoomOut'),
    pageOf: (page, total) => t('editor.status.page', { page, total }),
    words: (count) => t.plural('editor.status.words', count),
    context: t('editor.context'),
    command: (id, fallback) => lookup(`editor.cmd.${id}`, fallback),
    group: (name) => lookup(`editor.group.${slug(name)}`, name),
    tab: (name) => lookup(`editor.tab.${name}`, name),
    loading: t('editor.loading'),
    more: t('editor.more'),
    trapped: t('editor.trapped'),
    recover: t('editor.recover'),
    undoShared: t('editor.undoShared'),
    collapseToolbar: t('office.toolbar.collapse'),
    expandToolbar: t('office.toolbar.expand'),
    readOnly: t('office.mode.view'),
  }
}
