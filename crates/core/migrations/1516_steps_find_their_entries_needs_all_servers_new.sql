CREATE INDEX nodes_folders ON public.nodes USING btree (owner_id, id) WHERE is_dir;
CREATE INDEX nodes_modified_by ON public.nodes USING btree (modified_by) WHERE modified_by IS NOT NULL;
CREATE INDEX nodes_draft_by ON public.nodes USING btree (draft_by) WHERE draft_by IS NOT NULL;
CREATE INDEX file_activity_actor ON public.file_activity USING btree (actor_id) WHERE actor_id IS NOT NULL;
CREATE INDEX file_comments_author ON public.file_comments USING btree (author_id) WHERE author_id IS NOT NULL;
