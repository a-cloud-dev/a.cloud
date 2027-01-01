((SELECT receives_files($1)) AND waits_for($1, n.id))
