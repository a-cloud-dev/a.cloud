import { useState } from 'react'
import { router } from '@inertiajs/react'
import { httpApi } from '@/http/client'
import { useRequest } from '@/http/useRequest'
import type { ImportUsersResult } from '@/types/api'
import { useT } from '@/i18n'
import { useShowsPosition } from '@/http/useShowsPosition'
import { Button } from '@/ui/Button'
import { Callout } from '@/ui/Callout'
import { Dialog, DialogActions } from '@/ui/Dialog'
import { Checkbox } from '@/ui/Fields'
import { saveText } from '@/ui/dom/saveText'
import { FileButton } from '@/ui/FileButton'
import { InlineInput, StatusChip } from '@/ui/kit'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/ui/Table'
import { Card } from '@/ui/Card'
import { problemText, readyCount, resultCsv } from './importModel'
import { DownloadIcon, FileUpIcon } from 'lucide-react'

type Step = { kind: 'edit' } | { kind: 'preview'; result: ImportUsersResult } | { kind: 'done'; result: ImportUsersResult }

const EDIT: Step = { kind: 'edit' }

export function ImportDialog({ onClose }: { onClose: () => void }) {
  const t = useT()
  const showsPosition = useShowsPosition()
  const [csv, setCsv] = useState('')
  const [strict, setStrict] = useState(false)
  const [step, setStep] = useState(EDIT)
  const { error, busy, run } = useRequest()
  const send = (dryRun: boolean) =>
    run(async () => {
      const result = await httpApi.importUsers({ csv, dryRun, allOrNothing: strict })
      if (!dryRun) router.reload({ only: ['users', 'hasMore'] })
      setStep({ kind: dryRun ? 'preview' : 'done', result })
    })
  return (
    <Dialog onClose={onClose} title={t('admin.import.title')} description={t('admin.import.lead')} width={720}>
      {step.kind === 'edit' ? (
        <div className="grid grid-cols-1 gap-3">
          <p className="text-sm text-muted-foreground">{t(showsPosition ? 'admin.import.columnsWithPosition' : 'admin.import.columns')}</p>
          <InlineInput variant="outlined" multiline label={t('admin.import.paste')} placeholder={t(showsPosition ? 'admin.import.sampleWithPosition' : 'admin.import.sample')} value={csv} onChange={(event) => setCsv(event.target.value)} height={200} />
          <div className="flex flex-wrap items-center gap-3">
            <FileButton icon={FileUpIcon} label={t('admin.import.file')} accept=".csv,text/csv,text/plain" onPick={(file) => void file.text().then(setCsv)} />
            <Checkbox label={t('admin.import.allOrNothing')} checked={strict} onChange={(event) => setStrict(event.target.checked)} />
          </div>
          {error ? <Callout tone="warning">{error}</Callout> : null}
          <DialogActions>
            <Button onClick={onClose}>{t('common.cancel')}</Button>
            <Button variant="filled" disabled={busy || csv.trim() === ''} onClick={() => void send(true)}>
              {t('admin.import.preview')}
            </Button>
          </DialogActions>
        </div>
      ) : (
        <div className="grid gap-3">
          <p className="text-sm text-muted-foreground">{step.kind === 'preview' ? t('admin.import.rows', { ok: readyCount(step.result.rows), n: step.result.rows.length }) : t('admin.import.done', { n: step.result.created })}</p>
          {step.kind === 'done' && step.result.rows.some((row) => row.generatedPassword) ? <Callout tone="warning">{t('admin.import.passwords')}</Callout> : null}
          <Card flush className="max-h-96 overflow-y-auto">
            <Table aria-label={t('admin.import.title')}>
              <TableHeader>
                <TableRow>
                  <TableHead className="w-16">{t('admin.import.line')}</TableHead>
                  <TableHead>{t('admin.users.col.username')}</TableHead>
                  <TableHead>{t('admin.import.problems')}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {step.result.rows.map((row) => (
                  <TableRow key={row.line}>
                    <TableCell className="text-muted-foreground">{row.line}</TableCell>
                    <TableCell>{row.username}</TableCell>
                    <TableCell className="whitespace-normal">
                      {row.problems.length > 0 ? (
                        <ul className="grid gap-0.5 py-1 text-sm text-destructive">
                          {row.problems.map((problem) => (
                            <li key={`${problem.field}-${problem.code}`}>{problemText(t, problem)}</li>
                          ))}
                        </ul>
                      ) : (
                        <StatusChip label={step.kind === 'done' ? (row.created ? t('admin.import.created') : t('admin.import.failed')) : t('admin.import.ok')} signal="green" />
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </Card>
          {error ? <Callout tone="warning">{error}</Callout> : null}
          <DialogActions>
            {step.kind === 'preview' ? (
              <>
                <Button onClick={() => setStep(EDIT)}>{t('admin.import.back')}</Button>
                <Button variant="filled" disabled={busy || readyCount(step.result.rows) === 0} onClick={() => void send(false)}>
                  {t('admin.import.create', { n: readyCount(step.result.rows) })}
                </Button>
              </>
            ) : (
              <>
                <Button variant="outlined" icon={DownloadIcon} onClick={() => saveText('import-result.csv', resultCsv(step.result))}>
                  {t('admin.import.download')}
                </Button>
                <Button variant="filled" onClick={onClose}>
                  {t('admin.import.close')}
                </Button>
              </>
            )}
          </DialogActions>
        </div>
      )}
    </Dialog>
  )
}
