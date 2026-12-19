## 1. Engine
- [x] 1.1 `songsearch.rs`: library hits, YouTube and iTunes parsing, cache, rate limit, pick sanitizing, tests
- [x] 1.2 Wish pick in `requests.rs`; library pick decides the song in `judge_wish`
- [x] 1.3 `GET /api/guest/search`; YouTube key in the keychain; Amazon download link

## 2. UI
- [x] 2.1 `SongSearch.vue` with video, preview and details; test
- [x] 2.2 Guest page: pick, responsive layout, kiosk mode
- [x] 2.3 Desktop: YouTube key and kiosk link in guest settings, Amazon link and pick source in the wishes panel
- [x] 2.4 Texts in all locales

## 3. Kiosk
- [x] 3.1 Start screen with the chosen languages, language menu limited to them
- [x] 3.2 Cart of up to five songs, `POST /api/guest/cart`
- [x] 3.3 Tablet layouts (upright, sideways), kiosk options kept by an installed app

## 3b. Site
- [x] 3.1 Website feature `guestsearch`, demo fixtures, roadmap 0.4.0

## 4. Later
- [x] 4.1 Picked YouTube videos play through the YouTube source (#183)
