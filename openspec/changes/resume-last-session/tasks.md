# Tasks

- [x] 1.1 Session stores the playing song and position; written on changes, every 5 s for the position, on close; atomic write
- [x] 1.2 Player `resume_at`: paused at the saved position, shown while decoding
- [x] 1.3 Restore keeps repeated songs and reads files not yet scanned
- [x] 1.4 Tests (engine), website text

## Fix #262

- [x] 2.1 Saving survives a held file on Windows (retry, write in place, newer of file and spare copy); saver retries until written
- [x] 2.2 After a start the next song waits held on the second deck; with nothing playing the first song waits at its start
