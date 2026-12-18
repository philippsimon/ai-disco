# Proposal: Guest wishes

## Why

Party guests want to influence the music. A page on their phone lets them
wish for a song, a genre or anything in free text ("French songs", "US pop
music"). The DJ app fits wishes in soon when they suit the party, and the
DJ decides about the rest.

## What Changes

- Public guest page `guest.html`, served by the app on the local network
  (QR code in the desktop app). No login; the DJ remote stays protected by
  its password.
- Guests see the song playing now and the next songs with estimated start
  times, wish for a song or a style (genre / free text), and see the status
  and estimated start of their own wishes.
- Each wish is judged: with a Claude API key, Claude finds the wished song
  in the library (or picks a few songs for a style) and decides whether it
  fits the occasion and the current mood; without a key a local text match
  is used and the genre is compared with the songs around.
- Fitting wishes are scheduled automatically (if the DJ allows it) right
  after the next song, behind earlier wishes. Others wait for the DJ, who
  can approve (the playlist then plays the wished style for a while) or
  reject them, in the desktop app and on the DJ remote.
- Limits against spam: at most 3 open wishes per guest device, 20 s between
  wishes, text length 2..120.

## Capabilities

### New Capabilities

- `guest-requests`: guest page, wish judging, scheduling and DJ approval.

### Modified Capabilities

None (the DJ remote gains a wishes list; its login rules are unchanged).

## Impact

No new dependencies. Wishes live in memory only (a party at a time). With
a key, the wish text and the library metadata go to the Claude API.
