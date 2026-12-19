# 0009. Streaming sources besides Amazon Music

- Status: Accepted
- Date: 2026-12-19
- Deciders: Philipp (owner)

## Context

AI Disco plays local files. Amazon Music was the planned streaming source,
but its Web API is a closed beta that hands out DRM-protected streams only:
no raw audio, so no beat analysis, no mixing and no light show that follows
the music (see project notes behind ADR-0004). Established DJ apps (djay,
Serato, rekordbox, Traktor, VirtualDJ) stream from TIDAL, Beatport/Beatsource
LINK, SoundCloud and Apple Music. Issue #99 asks which of these an
open-source desktop app could use, on which terms, and whether to stay
local-only.

What all four have in common (research 2026-12-19):

| Service | How DJ apps get it | Public API for mixing? | Notes |
| --- | --- | --- | --- |
| TIDAL | Partner list "DJ": Algoriddim, Denon DJ, DJUCED, edjing, Pioneer DJ, Serato | No. The public TIDAL developer API covers catalogue and playback in TIDAL's own player, not decoded audio for two decks | Needs a business partnership; no application form on tidal.com/partners |
| Beatport / Beatsource LINK | SDK given to DJ software vendors (Serato, Traktor, rekordbox, djay, VirtualDJ) | No public SDK | Electronic / open-format catalogue; offline locker only on higher tiers |
| SoundCloud DJ | Integrations with VirtualDJ, Serato, rekordbox, djay, edjing, Denon, Mixvibes, DEX3, DJUCED | No public DJ API; the public SoundCloud API does not give mixable streams of the full catalogue | SoundCloud says the DJ plan is for private/practice use, not club or venue performance |
| Apple Music | "DJ with Apple Music" in rekordbox, Serato, djay, Denon, Engine DJ (since 2025) | No. MusicKit's player owns the queue and crossfade; no independent decks or PCM access. Apple has not answered developer questions about a DJ entitlement | Partnership with Apple only |

So every service gates DJ use behind a commercial partnership with the DJ
software vendor, usually with DRM inside a vendor SDK that may not be
redistributed in open source. Several plans also exclude public
performance, which is exactly a party.

## Options

### Option A: Stay local-only (files the DJ owns or buys as downloads)
- Pros: works today, offline at the venue, full analysis and light show,
  no partner contracts, no DRM in an MIT codebase, no account costs.
- Cons: the DJ has to own the files; no "any song on request" from a
  100-million-song catalogue.

### Option B: Apply for a partnership (TIDAL or Beatport/Beatsource first)
- Pros: huge catalogue, matches what commercial DJ apps offer.
- Cons: requires a company/legal entity, contracts and likely fees or
  revenue share; SDKs are closed and usually DRM-bound, which conflicts with
  an MIT open-source build that anyone can compile; approval is uncertain
  and slow; offline use at the venue is limited.

### Option C: Purchase links instead of streaming
- Pros: guest wishes for songs that are not in the library could show a
  "buy on Beatport / Bandcamp / iTunes" link to the DJ, so the library grows
  with files the app can fully analyse. No API contract needed for plain
  search links.
- Cons: the song is not playable right away.

### Option D: YouTube links played in an app window, analysis only (#183)
- How: the app opens the video in its own webview window, taps the sound of
  the page's video element with Web Audio and analyses it (live beats, and
  ahead of time hidden and silent at 2x, cached under the video ID). No
  audio is stored; a system-loopback fallback keeps the lights following
  if the tap is blocked.
- Pros: almost any song a guest wishes for is playable at once, with the
  light show following it and, after the analysis, waveform and beat grid.
- Cons: tapping YouTube's page goes beyond YouTube's terms of service and
  can be blocked technically at any time; no transition effects or
  loudness normalisation on the YouTube side; internet and ads; public
  performance licences (e.g. GEMA) as with any source.

## Decision

Accepted by the owner on 2026-12-19: **Option A, stay local-only, plus
find links instead of streaming** (a variant of C, issue #177).

A guest wish for a song that is not in the library gets, on the DJ's
request:

- a YouTube search link (built locally, no request);
- a song.link page that lists shops (iTunes, Amazon, Bandcamp, ...) and
  YouTube and streaming services for that song in one place, found through
  the public iTunes Search API (no key, no account);
- the iTunes Store page as a direct purchase link.

The links open in the browser; the app opens only these hosts. Option B is
revisited only if the project gets a legal entity and a closed-source build
channel. The roadmap's "Later" entry now reads "streaming services such as
Amazon Music, as soon as one offers an open API that allows mixing".

Also accepted on 2026-12-19: **Option D** (Philipp: YouTube links as a
source, "bitte zeitnah umsetzen"; openspec change `add-youtube-source`, #183).
Guests can pick YouTube videos from search suggestions (#184).

## Consequences

- No DRM and no stored streamed audio in the repository (YouTube songs are
  only analysed, option D); the light show and analysis
  stay reproducible from local files (AGENTS.md).
- The website keeps saying "your music stays local".
- The song.link public API is being retired, so the app only builds
  song.link page URLs from the iTunes track id and never calls that API.
- If a service opens a public DJ API later, it fits behind the same `Track`
  abstraction as local files; this ADR gets superseded then.

## Sources

- TIDAL partners and DJ page: https://tidal.com/partners, https://tidal.com/djs
- djay streaming options: https://help.algoriddim.com/hc/en-us/articles/360012493060-What-streaming-service-options-are-available-in-djay
- Beatport/Beatsource LINK in Serato and Traktor: https://the-drop.serato.com/?p=4695, https://djmag.com/news/native-instruments-adds-beatport-and-beatsource-link-traktor-pro-3
- SoundCloud DJ: https://help.soundcloud.com/hc/en-us/articles/48272877580443-Get-Started-With-SoundCloud-DJ
- Apple Music in DJ apps: https://mixmag.net/read/rekordbox-adds-apple-music-support-alphatheta-update-software-dj-tech ; developer question without answer: https://developer.apple.com/forums/thread/843627
- Serato streaming overview: https://serato.com/dj/pro/music-streaming
