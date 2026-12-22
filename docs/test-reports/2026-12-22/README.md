# Shared components for schedules and access

Pictures of `ScheduleGrid`, `AccessDialog`, `ImageCropper` and `SortableTree` in `bilder`, taken from test servers with generated data.

## A week with 500 entries

500 entries in one week, production build, real server and PostgreSQL, Chromium, the base commit `090da3f` against this branch. Median in ms, range in brackets.

| Measured | Before | After |
| --- | --- | --- |
| Page drawn | 578 (567–620) | 581 (565–635) |
| From the entries' response to drawn | 104 | 106 |
| Going back to the week | 116 (97–179) | 110 (96–118) |
| Dragging, main thread per move | 2.8 | 2.8 |
| Dragging, worst frame | 16.8 | 16.8 |
| Drop until drawn | 32.8 | 25.6 |
| Page drawn, CPU 4× slower | 1672 (1606–1817) | 1739 (1676–1785) |
| Going back, CPU 4× slower | 601 | 569 |
| Dragging, main thread per move, 4× slower | 11.9 | 11.7 |
| Dragging, worst frame, 4× slower | 33.4 | 33.4 |
| Drop until drawn, 4× slower | 200 (194–224) | 167 (162–183) |

7 runs at full speed, 5 runs slowed down. First drawing and dragging are the same within the noise. Only the drop is faster, by about a fifth.
