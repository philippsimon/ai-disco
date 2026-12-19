## Decisions

- **No streaming, no song.link API.** The song.link public API is being
  retired; the page URL `https://song.link/i/<itunes track id>` needs no
  API. The iTunes Search API is public, needs no key and is only called on
  the DJ's click, with the wish text only.
- **YouTube without a request.** The search URL is built locally, so it
  works even when the lookup fails or the venue is offline.
- **Host allowlist.** `wish_open_link` refuses every URL that is not https on
  www.youtube.com, song.link or Apple's music/iTunes hosts, so guest text can
  never make the app open other sites.
