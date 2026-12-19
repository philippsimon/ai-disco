# Design: Update notice

- Version order: `X.Y.Z-test` is older than `X.Y.Z`; tags that are not
  versions (`main-latest`) are ignored; never suggest a downgrade.
- Unauthenticated GitHub API (60 requests/hour per IP) is plenty for one
  check a day; failures are silent, since the venue may be offline.
- A dismissed version is remembered in the webview's localStorage, so the
  notice comes back only for a newer one.
- `updates_open` accepts only `https://github.com/philippsimon/ai-disco/releases/`
  URLs, so the command cannot be used to open arbitrary links.
