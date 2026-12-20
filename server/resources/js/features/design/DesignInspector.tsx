import type { KeyboardEvent } from 'react'
import { BoxSelectIcon, EyeIcon, EyeOffIcon, LockKeyholeIcon, MoveHorizontalIcon, MoveVerticalIcon, RotateCwIcon, UnlockKeyholeIcon } from 'lucide-react'
import { useT } from '@/i18n'
import { Button, IconButton } from '@/ui/Button'
import { Icon } from '@/ui/Icon'
import { PropertyField, PropertySection } from '@/ui/editor/PropertyPanel'
import { InlineInput } from '@/ui/kit'
import type { DesignAction, DesignLayer, RectangleProperties, TextProperties } from './model'

type Props = {
  layer: DesignLayer | undefined
  canManage: boolean
  canRename: boolean
  canTransform: boolean
  authoring: boolean
  onEditText: (returnFocus: HTMLButtonElement) => void
  onAction: (action: DesignAction) => void
}

const isHex = (value: string) => /^#(?:[\da-f]{6}|[\da-f]{8})$/i.test(value)
const rounded = (n: number) => String(Math.round(n * 100) / 100)

function fieldKey(event: KeyboardEvent<HTMLElement>, saved: string) {
  if (event.key === 'Escape' && event.currentTarget instanceof HTMLInputElement) {
    event.stopPropagation()
    event.currentTarget.value = saved
    event.currentTarget.blur()
  } else if (event.key === 'Enter') event.currentTarget.blur()
}

export function DesignInspector({ layer, canManage, canRename, canTransform, authoring, onEditText, onAction }: Props) {
  const t = useT()
  if (!layer) return (
    <div className="grid gap-2 p-4 text-sm">
      <Icon icon={BoxSelectIcon} size={20} className="text-muted-foreground" />
      <p className="font-medium">{t('design.workspace.noSelection')}</p>
      <p className="text-muted-foreground">{t('design.workspace.inspectHint')}</p>
    </div>
  )
  const text = authoring && layer.kind === 'text' ? layer.text : undefined
  const transformOp = authoring && layer.kind === 'frame' ? 'frame.update' : text ? 'text.update' : 'rectangle.update'
  const update = (props: RectangleProperties | TextProperties) => onAction({ op: transformOp, args: { id: layer.id, ...props } })
  const paint = layer.fill ?? ''
  const target = [
    { field: 'x', label: t('design.workspace.x'), symbol: 'X' },
    { field: 'y', label: t('design.workspace.y'), symbol: 'Y' },
    { field: 'width', label: t('design.workspace.width'), icon: MoveHorizontalIcon },
    { field: 'height', label: t('design.workspace.height'), icon: MoveVerticalIcon },
    { field: 'rotation', label: t('design.workspace.rotation'), icon: RotateCwIcon },
  ] as const
  return (
    <div className="min-w-0">
      <PropertySection
        title={t('design.workspace.selection')}
        actions={(
          <div className="flex items-center gap-1">
            <IconButton
              small icon={layer.visible ? EyeIcon : EyeOffIcon}
              label={t(layer.visible ? 'design.workspace.hideLayer' : 'design.workspace.showLayer', { name: layer.name })}
              disabled={!canManage}
              onClick={() => onAction({ op: 'layer.update', args: { id: layer.id, visible: !layer.visible } })}
            />
            <IconButton
              small icon={layer.locked ? LockKeyholeIcon : UnlockKeyholeIcon}
              label={t(layer.locked ? 'design.workspace.unlockLayer' : 'design.workspace.lockLayer', { name: layer.name })}
              disabled={!canManage}
              onClick={() => onAction({ op: 'layer.update', args: { id: layer.id, locked: !layer.locked } })}
            />
          </div>
        )}
      >
        <PropertyField label={t('design.workspace.layerName')}>
          <InlineInput
            key={`${layer.id}:${layer.name}`}
            label={t('design.workspace.layerName')}
            defaultValue={layer.name}
            readOnly={!canRename}
            selectOnFocus
            onKeyDown={(event) => fieldKey(event, layer.name)}
            onBlur={(event) => {
              const input = event.currentTarget
              if (!(input instanceof HTMLInputElement)) return
              if (input.value === layer.name) return
              const name = input.value.trim()
              if (canRename && name && name !== layer.name) onAction({ op: 'layer.update', args: { id: layer.id, name } })
              else input.value = layer.name
            }}
          />
        </PropertyField>
      </PropertySection>
      <PropertySection title={t('design.workspace.layout')}>
        <div className="grid grid-cols-2 gap-x-3 gap-y-2.5">
          {target.map(({ field, label, ...symbol }) => (
            <PropertyField key={field} label={label} wide={field === 'rotation'}>
              <InlineInput
                key={`${layer.id}:${layer[field]}`}
                label={label}
                defaultValue={rounded(layer[field])}
                readOnly={!canTransform || (Boolean(text) && (field === 'width' || field === 'height'))}
                selectOnFocus
                startIcon={'icon' in symbol ? <Icon icon={symbol.icon} size={14} /> : <span aria-hidden className="text-xs text-muted-foreground">{symbol.symbol}</span>}
                onKeyDown={(event) => fieldKey(event, rounded(layer[field]))}
                onBlur={(event) => {
                  const input = event.currentTarget
                  if (!(input instanceof HTMLInputElement)) return
                  const raw = input.value.trim()
                  if (raw === rounded(layer[field])) return
                  const value = Number(raw.replace(',', '.'))
                  if (canTransform && (!text || (field !== 'width' && field !== 'height')) && raw && Number.isFinite(value) && (field !== 'width' && field !== 'height' || value > 0) && value !== layer[field]) update({ [field]: value })
                  else input.value = rounded(layer[field])
                }}
                inputProps={{ inputMode: 'decimal' }}
              />
            </PropertyField>
          ))}
        </div>
      </PropertySection>
      {text ? (
        <PropertySection title={t('design.workspace.textTool')}>
          <p className="max-h-24 overflow-y-auto whitespace-pre-wrap break-words text-sm">{text.characters === null ? t('design.workspace.textTooLong') : text.characters || t('design.workspace.emptyText')}</p>
          <Button compact variant="outlined" disabled={!canTransform || text.characters === null} onClick={(event) => onEditText(event.currentTarget)}>{t('design.workspace.editText')}</Button>
          <PropertyField label={t('design.workspace.fontFamily')}>
            <InlineInput key={`${layer.id}:${text.fontFamily}`} label={t('design.workspace.fontFamily')} defaultValue={text.fontFamily}
              readOnly={!canTransform} selectOnFocus
              onKeyDown={(event) => fieldKey(event, text.fontFamily)}
              onBlur={(event) => {
                const input = event.currentTarget
                if (!(input instanceof HTMLInputElement)) return
                const fontFamily = input.value.trim()
                if (canTransform && fontFamily && fontFamily !== text.fontFamily) update({ fontFamily })
                else input.value = text.fontFamily
              }} />
          </PropertyField>
          <PropertyField label={t('design.workspace.fontSize')}>
            <InlineInput key={`${layer.id}:${text.fontSize}`} label={t('design.workspace.fontSize')} defaultValue={rounded(text.fontSize)}
              readOnly={!canTransform} selectOnFocus inputProps={{ inputMode: 'decimal' }}
              onKeyDown={(event) => fieldKey(event, rounded(text.fontSize))}
              onBlur={(event) => {
                const input = event.currentTarget
                if (!(input instanceof HTMLInputElement)) return
                const value = Number(input.value.trim().replace(',', '.'))
                if (canTransform && Number.isFinite(value) && value >= 1 && value <= 512 && value !== text.fontSize) update({ fontSize: value })
                else input.value = rounded(text.fontSize)
              }} />
          </PropertyField>
        </PropertySection>
      ) : null}
      {layer.kind.toLowerCase() === 'rectangle' || (authoring && (layer.kind === 'frame' || text)) ? (
        <PropertySection title={t('design.workspace.appearance')}>
          <PropertyField label={t('design.workspace.fill')}>
            <InlineInput
              key={`${layer.id}:${paint}`}
              label={t('design.workspace.fill')}
              defaultValue={paint}
              placeholder={t('design.workspace.fillHint')}
              readOnly={!canTransform}
              selectOnFocus
              startIcon={<svg aria-hidden className="size-4 shrink-0" viewBox="0 0 16 16"><rect x="0.5" y="0.5" width="15" height="15" rx="3" fill={isHex(paint) ? paint : 'transparent'} className="stroke-input" /></svg>}
              onKeyDown={(event) => fieldKey(event, paint)}
              onBlur={(event) => {
                const input = event.currentTarget
                if (!(input instanceof HTMLInputElement)) return
                const fill = input.value.trim().toLowerCase()
                if (canTransform && (isHex(fill) || fill === 'none') && fill !== paint.toLowerCase()) update({ fill })
                else input.value = paint
              }}
            />
          </PropertyField>
        </PropertySection>
      ) : null}
    </div>
  )
}
