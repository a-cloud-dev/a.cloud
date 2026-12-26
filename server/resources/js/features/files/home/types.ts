import type { FileEntry, Person } from '@/types/api'

type SuggestionReason = 'modified_by_me' | 'modified_by_other' | 'created_by_me' | 'shared_with_me' | 'opened_by_me'

export type Suggestion = { entry: FileEntry; reason: SuggestionReason; at: number; by: Person | null }

export type FilesHome = { folders: FileEntry[]; files: Suggestion[] }
