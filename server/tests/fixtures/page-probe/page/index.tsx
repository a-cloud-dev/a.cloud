import { Button, definePlugin, FileField, Form, Image, List, ListItem, Page, RichText, Surface, TextField, useForm, useState, useT, useVisit } from '@a-cloud/ui'
import { post, type NewNote, type Note } from './generated.ts'

function Notes({ notes = [] }: { notes?: Note[] }) {
  const t = useT()
  const form = useForm<Pick<NewNote, 'title'>>({ title: '' })
  return (
    <Page title={t('notes')}>
      <Form error={form.error} onSubmit={() => form.post(post('/'), { onSuccess: form.reset })}>
        <TextField label={t('title')} {...form.field('title')} />
        <Button type="submit" variant="filled" disabled={form.processing}>{t('add')}</Button>
      </Form>
      <List empty={t('empty')}>
        {notes.map((note) => <ListItem key={note.id} title={note.title} to={`/${note.id}`} />)}
      </List>
    </Page>
  )
}

function One({ note }: { note?: Note }) {
  const t = useT()
  const visit = useVisit()
  const [files, setFiles] = useState<string[]>([])
  return (
    <Page title={note?.title ?? ''}>
      <RichText label={t('text')} value={null} session={{ kind: 'note', id: String(note?.id) }} onSave={() => undefined} />
      <FileField label={t('picture')} accept="image/*" onChange={(picked) => setFiles(picked.map((file) => file.id))} />
      <Button variant="filled" disabled={files.length === 0} onPress={() => void visit('post', post(`/${note?.id}/picture`), {}, { files })}>
        {t('attach')}
      </Button>
      {note?.picture ? <Image file="picture" alt={t('picture')} /> : null}
    </Page>
  )
}

function Pictured({ file = '', version = '' }: { file?: string; version?: string }) {
  return (
    <Page title="Pictured">
      <List tiles label="Recent">
        <ListItem title="Harbour" leading={[{ kind: 'preview', file, version, name: 'harbour.txt' }]} />
      </List>
    </Page>
  )
}

function Kept() {
  return (
    <Page title="Kept">
      <Surface name="keeper" label="Keeper" />
    </Page>
  )
}

definePlugin({
  views: { Kept, Notes, One, Pictured },
  messages: {
    en: { notes: 'Notes', title: 'Title', add: 'Add', empty: 'No notes yet', picture: 'Picture', attach: 'Attach', text: 'Text' },
    de: { notes: 'Notizen', title: 'Titel', add: 'Hinzufügen', empty: 'Noch keine Notizen', picture: 'Bild', attach: 'Anhängen', text: 'Text' },
  },
})
