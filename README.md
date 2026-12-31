<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="120" alt="AI Disco logo" />
</p>

<h1 align="center">AI Disco</h1>

<p align="center">
  <strong>Your AI DJ. Playlist, mix and light show for any party.</strong>
</p>

<p align="center">
  <a href="https://philippsimon.github.io/ai-disco/video/ai-disco-tour.mp4"><strong>▶ Watch the video</strong></a> ·
  <a href="https://philippsimon.github.io/ai-disco/">Website</a> ·
  <a href="https://github.com/philippsimon/ai-disco/releases/latest">Download</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <a href="https://github.com/philippsimon/ai-disco/actions/workflows/ci.yml"><img src="https://github.com/philippsimon/ai-disco/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/philippsimon/ai-disco/releases/latest"><img src="https://img.shields.io/github/v/release/philippsimon/ai-disco?include_prereleases&label=release" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-c86bff" alt="MIT licence" /></a>
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-3fd0ff" alt="Windows, macOS, Linux" />
</p>

Tell AI Disco what you are celebrating. It builds the playlist, mixes the
songs like a DJ and turns your lights into a show that follows the beat, the
chorus and the lyrics. Guests send wishes from their phones, and you keep
control from yours.

<p align="center">
  <a href="https://philippsimon.github.io/ai-disco/">
    <img src="https://philippsimon.github.io/ai-disco/screenshots/desktop-playlist.png" width="820" alt="AI Disco desktop app: music library, playlist with start times and crossfade controls" />
  </a>
</p>

> 🎬 **See it in action:** a short [tour video](https://philippsimon.github.io/ai-disco/video/ai-disco-tour.mp4),
> recorded live in the app, shows a birthday, a wedding, a company event and a
> home disco. Every release attaches it to the
> [release](https://github.com/philippsimon/ai-disco/releases/latest) and the
> [website](https://philippsimon.github.io/ai-disco/#video) shows it at the top.

## Features

<!-- features:start (generated from site/content.json by scripts/site/readme.mjs) -->
| | Feature | Status |
| --- | --- | --- |
| ✨ | **A playlist for the occasion.** Describe the event in your own words, like "40th birthday, 80s and 90s, slow songs at the end", and the AI picks and orders the songs from your library. No idea yet? Leave it empty and get the best mix of your library. Every song's key is detected and shown in Camelot notation; the AI orders songs so keys mix, and the playlist marks a key clash. | Available |
| 🧠 | **Your choice of AI.** Plan with Claude, with a free Gemini key, or with a local model through Ollama that runs offline on your computer. Guest wishes use the same AI. | Available |
| 🎚️ | **Mixes like a DJ.** Two decks with smooth crossfades. Fade into any song or cut right away, and see when each upcoming song starts. Fades start on the beat at the start of a phrase, and the next song is matched to the tempo while both play. Each transition gets a style that fits: bass swap, filter sweep, echo out, brake or a hard cut on the beat. Pre-listen to any song on headphones through a second output while the party plays on. | Available |
| 🔊 | **Even loudness, safe peaks.** Every song is measured (EBU R128) and played at the same loudness, so no song is suddenly too loud or too quiet. A limiter keeps the master below a peak you choose. Quiet hours and a dinner level turn the music down at set times, with a warning when the level limit is reached. Never silent: a lost audio device is restarted, unreadable songs are skipped, the library fills in when the playlist runs out, and you can record the whole set. | In development |
| 〰️ | **See the beat coming.** Like in DJ software, the waveforms of the playing and the next song run above the music view, with every detected beat and bar marked, so you see the transition line up. The same beat grid drives the light show and the beat-matched mixes. Songs are analysed in the background, the next ones first; a song you pull to the top is analysed right away and fills in live: its beats show and drive the lights while the rest is still being analysed. Results are cached per song content, so renamed files keep them. The lanes are decks A and B: the next song always loads into the free deck, the old one keeps running while it fades out, and a level per deck and an A–B crossfader show the mix. | In development |
| ▶️ | **A YouTube link as a song.** Paste a YouTube link and it joins the playlist. The video plays in its own window, the app only listens to its sound to follow the beat and never stores it. Upcoming YouTube songs are analysed ahead of time, hidden and silent at double speed, so the waveform, the beat grid and beat-matched mixes are ready when they play. If YouTube blocks the tap, the lights follow the computer's sound output instead. Tapping YouTube's page goes beyond what YouTube's terms allow. Lyrics come from LRCLIB by the video's title, or else from the video's subtitles. Added YouTube songs stay in the library, with their analysis. Signed in with YouTube Premium, the videos play without ads. | In development |
| 🎤 | **Your MC for the big moments.** Welcome, dinner, first dance, last call: write announcements yourself or let the AI write them for your occasion. At the planned time or by button the app speaks them, turns the music down, calms the lights and shows the text on the screens. A talk button on the desktop and the phone (or voice detection on the microphone input) ducks the music for your own speeches. | In development |
| 🎛️ | **Everything at a glance.** The main screen shows only what matters during the party: the song playing now, the playlist and guest wishes. AI keys, phone remote, lights, video and images wait in one settings menu. The window fits any screen size. The play controls sit next to the waveforms at the top and the areas touch without gaps, so the playlist gets the most room. Adding music and guest wishes share one column of icon tabs; point at a tab to see its name. | In development |
| 📱 | **Phone remote.** Open the remote on your phone over Wi-Fi. See what is playing and what comes next, and fade or switch songs from the dance floor. Protected by a password. | Available |
| 💡 | **Light show that listens.** A DMX light show generated from each song: beats drive the flashes, the chorus gets the big moments, and words in the synced lyrics trigger colour cues. Art-Net, sACN and USB DMX interfaces. The Lights tab shows the stage live, with every DMX fixture and Hue lamp, next to styles, presets and live buttons; a new style blends in over two bars so moving heads glide instead of jumping. Cap the brightness of each lamp. | Available |
| 🎛️ | **Your rig, described once.** Describe every fixture and channel, name the figures of your lasers and import fixtures from the Open Fixture Library. The AI reads the descriptions and plans which figures each song shows. | Available |
| 🔦 | **Preview, approve, refine.** See each song's light show on a virtual stage, no DMX hardware needed. Switch the Lights tab between Live and Preview to try styles on any song and moment while the lamps keep playing, then take a style live. Approve a scene, or tell the AI in words what to change. Songs and their scenes are kept in readable YAML files, and approved scenes move to a new rig with one click. | Available |
| 🎚️ | **Groups that play together.** Put lamps into groups: each group runs its effects in sync while other groups do something else. Moving heads turn together, mirrored or with the mood of the song, and each group colours the song its own way, cool against warm or in harmony. Link the same lamps left and right of the stage, so they play as one and the heads move symmetrically. A slider per lamp or group sets how it follows the music: in time like a spot, or as ambience like a wash that crossfades slowly over several bars. | Available |
| 🧰 | **Rig templates.** Start from a typical mobile-DJ setup: pars and moving heads on a T-bar, a 4-bar system, heads at the booth and the back, totems with uplights, or add-ons like a pin spot, laser and fog. Fixtures come with placements and groups, so the show works right away. | Available |
| 🎚️ | **Light presets for every moment.** Switch to up to four named looks with one click, from blackout and bright white to a warm light for speeches. When the music pauses the lights keep their look, or switch to the preset you chose for pauses. | Available |
| 💡 | **Philips Hue joins the party.** No DMX gear? Your Philips Hue lamps play the show: pair the Hue Bridge once and tick the rooms, zones or single lamps to use; the app sets up its own entertainment area. Colour lamps follow beats, sections and lyrics in real time and ease instead of blinking; white-ambiance and white lamps join with soft white tones or brightness, alone or together with DMX lights and in your groups. | Available |
| 🎹 | **Live buttons for accents.** Add your own accents to the automatic show from the desktop or your phone: a blinder hit on the drop, a strobe burst, a colour hit, blackout while you hold the button, and a colour fader. Hits land on the next beat. | Available |
| 🎛️ | **MIDI controller and shortcuts.** Run the party with a cheap MIDI pad or the keyboard: next song, blackout, fog, blinder, strobe, looks and the light master on a fader. Press Learn, hit a pad, done. | Available |
| 🎚️ | **Hercules Inpulse 200 MK2 ready to go.** Plug in a Hercules DJControl Inpulse 200 MK2 and it just works; SHIFT + PLAY cuts to the next song. Put looks, light presets and live hits on the FX and Sampler pads, and the pads light up while their light set runs. | Available |
| 🎛️ | **Decks you play like a DJ.** A mixer between the decks like on DJ gear: tempo fader (±8 %, adjustable), gain, SYNC to lock tempo and beats, CUE for the headphones and a crossfader. Start the next song early, line it up on the headphones and mix it in by hand, or let the automix do it. | Available |
| 🎚️ | **A DJ mixer on screen.** Gain, EQ (high and low, or with a mid knob), filter and channel fader per deck, mirrored around main and headphone volume, with level LEDs and a MASTER button for the room mix on your headphones. Hide the parts you have on your controller with one click; the space bar makes the live waves small. | Available |
| 🧭 | **See the whole song at a glance.** Under each deck: intro, verses, choruses and breaks as a strip, the waveform of the whole song and hot cues 1 to 4, with cue 1 at the end of the intro. | Available |
| 🎯 | **Jump to hot cues.** Pads 1 to 4 next to PLAY jump to the song's hot cues; a click on a cue flag in the song overview does the same. A deck that has not started waits at the cue for PLAY. With an AI set up, it picks cues 2 to 4. | In development |
| 🎛️ | **Mute vocals, melody, bass and drums.** The app splits the songs of the playlist into vocals, melody, bass and drums in the background before they play. Each deck mutes and brings back every stem with one click, and the waveforms show the stems in their colours. Pick the fast standard model, a high-quality one or Demucs; the model downloads on first use. With a suitable graphics card the models can run on it, and Stem Fission joins them with the cleanest stems. A benchmark compares their speed with one of your songs. | In development |
| 🎛️ | **Play the decks from the Inpulse 200 MK2.** PLAY, SYNC, LOAD (loads the next song onto that deck), the headphone buttons, hot cue pads 1 to 4, volume faders, gain, EQ, filter, pitch faders and the crossfader of the Inpulse 200 MK2 drive decks A and B. A value set on screen stays until the knob moves, and the buttons light up with the deck's state. | In development |
| 🛡️ | **Safe by default.** When the app closes or crashes, every DMX channel goes dark, so no laser or strobe stays on. Photosensitivity protection keeps flashes to three per second, and zones keep lasers and moving heads away from the audience, whatever the AI plans. | Available |
| 🎚️ | **Channel test console.** Find out what every channel of a fixture does: pick it, move a slider per channel and watch the lamp, gobo or laser figure change, with the figure's name shown at each value. | Available |
| 🔎 | **Find and patch fixtures by RDM.** Search the DMX line for RDM fixtures over Art-Net or an ENTTEC DMX USB Pro: each reports its model and address, flashes on request, and auto-patch moves clashing fixtures to free addresses and adds them all with a matching fixture type. | Available |
| 🌫️ | **Fog timed for lasers.** Fog and haze machines join the show: the haze starts a few seconds before laser and beam moments so the beams are visible in the air, stays light while they play, bursts on the drop and clears in calm parts. Room size, a duty limit and a fog-off switch keep it under control. | Available |
| 🌈 | **Pixel effects on LED bars.** Cheap LED bars, pixel strips and matrices come alive: chases run across every bar once per bar of music, waves roll in the verses, level meters bounce with the loudness and sparkles flash on the beat, all in the colours of the show. OFL pixel fixtures import with their pixels. | Available |
| 🎙️ | **Sound-to-light.** Lights never wait: a song that is still being analysed follows the beats heard live, and with nothing playing in the app a line-in or microphone drives the show, for a live band or another DJ. | Available |
| 🎛️ | **Looks the pros use.** A library of proven looks from lighting technicians: ballyhoo, fans, crossing beams, floor sweeps, colour chases, rainbow waves, blackout before the drop, build-ups, plus moments like reception, first dance, entrance and last song. They adapt to any rig; pick one from the style list in the Lights tab, or let the AI light plan pick a look for each part of a song. | Available |
| 🎯 | **Beams that hit their mark.** Name places in the room, such as the dance floor, the mirror ball or the couple, and aim each moving head at them once. Send the heads there with one click, or let the AI light plan do it: a spot on the couple for the first dance, a sweep over the floor in the chorus. | Available |
| 🙋 | **Guest wishes.** Guests request songs, genres or just a vibe from their phones and see when their song is coming. You approve what does not fit, and the playlist adapts. A wish can carry a dedication that appears on the screens when the song starts, once you approve it. | Available |
| 🖼️ | **Your logo in the show.** Add the event logo, photos or sponsors, tag them and set priorities. The screens show them at fitting moments, and the lights take on the logo's colours. | Available |
| 🎥 | **Reads the room.** Optional webcam mood detection, processed only on your computer, nudges the playlist when the dance floor needs energy. | Available |
| 🖥️ | **Videos on every screen.** Music videos and visual effects on one or many screens, synced across computers, even spanning several monitors. Optional overlays show the song playing now, a QR code for guest wishes with the Wi-Fi, an info line and a countdown to midnight. An AI VJ mixes your royalty-free VJ loops for songs without a video, picked by colour and motion, cut on the beat. A live camera puts the guests on the screens, mirrored, as a kaleidoscope or in the song colours. Projection mapping fits the picture onto a wall or object by dragging its corners. | Available |
| 🎤 | **Sing along.** Karaoke on any screen: lyrics files with word timing, five artistic styles, an optional marker on the word being sung, and one colour scheme per song for lights, visuals and lyrics. Switch the lead vocals off to make any song real karaoke. | Available |
| ✅ | **Ready before the doors open.** One click prepares the whole playlist ahead of the party: beats and song parts analysed, lyrics fetched, light scenes planned. A checklist shows what is still missing, sound, lights, AI, remote and screens are checked, and a rig test lights one fixture at a time, so the evening runs without internet. | In development |
| 🧭 | **Set up in two minutes, or just try it.** A short first-run guide walks through your music folder, the AI, the phone remote and the lights. No music or lights yet? The demo adds generated songs with lyrics and a virtual rig, so you can try everything right away. | In development |
| 📶 | **Made for party Wi-Fi.** Phones reconnect by themselves and catch up when the Wi-Fi drops, and keep showing the last playlist meanwhile. Guests scan a big QR code on the video screens, and the app is also reachable as ai-disco.local. | In development |
| 🔔 | **Know when there is something new.** The app shows a small note when a new version is out, stable releases or, for testers, test builds too. On Windows and Linux it downloads in the background and installs only when you confirm, never in the middle of a show. On macOS you get the download link for now. | In development |
| 📚 | **A library that tidies itself.** Watch several music folders and new songs show up by themselves. Missing genre and year can be looked up on MusicBrainz, so the AI plans better playlists, and songs you have twice show once, from the best file. Pre-listen to any song on the headphones right in the library, with its whole waveform and a jump to every part, while the party plays on. A library tab of its own fills the screen: the folder tree with all sub-folders, YouTube songs, the stem model each song was split with, and one click to play a song next or add it at the end. | In development |
| 🔎 | **Find wished songs you don't have.** When a guest wishes a song that is not in your library, one click shows a YouTube search and a page with shops and services for that song, so you can buy it as a file and add it. No streaming, your music stays local. | In development |
| 🎯 | **Guests pick the exact song.** While guests type a wish they get suggestions: songs from your library first, then YouTube videos or the music catalogue. They watch the video or hear a preview before they send it. A computer at the party can run the wish page in kiosk mode. | In development |
| 💻 | **Windows, macOS and Linux.** One app for every desktop. Your music stays local; nothing is uploaded. | Available |
| 🌍 | **Speaks your language.** App, phone remote and website in English, German, French, Spanish, Brazilian Portuguese, Italian and Arabic. Picks your language automatically; switch any time. | Available |
| 👍 | **Guests vote and react.** Guests up-vote the songs coming up and react to the one playing: fire, love or too loud. Popular songs move up, bursts of fire flash the lights, and you see every reaction next to the wishes. No accounts, and every phone is rate limited. | Available |
| 📈 | **Learns from your parties.** Every event keeps its set list: when each song played, which ones you skipped, how the crowd moved and what guests wished. The AI favours your floor fillers next time, avoids what you always skip, and can skip repeats for the same guests. Export the set list as CSV or M3U. | Available |
| 💾 | **Save playlists and events.** Save a carefully prepared playlist, load it again or add it to the current one, and exchange playlists with other players as M3U. Save your event setup as a template to start the next wedding or birthday in seconds. After a crash or restart the last playlist is back, with the song that was playing paused where it stopped: press Play to continue. | Available |
| 🗓️ | **The evening in phases.** Reception, dinner, first dance, party, late night: give each phase its mood, energy and fixed songs like the first dance. The AI plans the whole evening with one energy curve, and the app moves to the next phase by button or on time. | Available |
| 🔄 | **Live replanning.** Every few songs, or when you ask, the AI looks at the next songs again: for the crowd's mood, guest wishes and what has been played. You see what would change and apply it with one click. Lock songs you want to keep; guest wishes stay in place. | Available |
| 🚫 | **Do-not-play list.** "No Schlager" or a kids' party? Block songs, artists and genres and switch off explicit lyrics. The AI playlist and guest wishes keep to it, and guests get a friendly answer. | Available |
| 🕺 | **Reads the dance floor.** With the optional webcam, the app sees how full the floor is and how it reacts to every song change: filled, held or emptied. An emptying floor can be rescued with a song that filled this crowd's floor before, and the AI learns which songs work. Only movement numbers, no pictures are stored. | Available |
<!-- features:end -->

## Made for your occasion

- 🎂 **Birthday party:** "40th birthday, 80s and 90s hits, slow songs after
  midnight." Set it up in a minute and enjoy your own party.
- 💍 **Wedding:** dinner music, the opening dance on cue, then a full dance
  floor. Guests send their wishes, you approve them from your phone.
- 🏢 **Company event:** background music during talks, a smooth switch to
  party mode afterwards, and a light show that makes any room look like a club.
- 🏠 **Home disco:** a few DMX lights, a laptop and your music library, and
  the living room becomes a dance floor.

## How it works

1. **Install** the app for Windows, macOS or Linux from the
   [latest release](https://github.com/philippsimon/ai-disco/releases/latest).
2. **Add your music:** choose your music folder. Your files never leave your
   computer.
3. **Build the playlist:** add songs, or describe the occasion and let the AI
   build it.
4. **Connect your phone:** set a DJ password and scan the QR code.
5. **Party:** fade or switch songs from your phone while AI Disco mixes and
   runs the lights.

<p align="center">
  <img src="https://philippsimon.github.io/ai-disco/screenshots/desktop-remote.png" width="560" alt="Desktop app showing the QR code for the phone remote" />
  &nbsp;
  <img src="https://philippsimon.github.io/ai-disco/screenshots/remote-now-playing.png" width="200" alt="Phone remote with the current song and fade and cut buttons" />
</p>

The [website](https://philippsimon.github.io/ai-disco/) has the full guide.
Its screenshots and the tour video are generated from the current app on
every change, so they always show what you get.

## Music sources

AI Disco plays your **local music files**. Amazon Music support is planned
where its API allows it (the API is in closed beta and only offers
DRM-protected streams).

## Contributing

AI Disco is built in the open, mostly by AI coding agents working through
specs, tickets and reviewed pull requests. Start with [AGENTS.md](AGENTS.md),
the [ADR index](docs/adr/README.md), [docs/workflow.md](docs/workflow.md) and
[docs/scrum.md](docs/scrum.md).

Stack: Tauri 2 (Rust engine) + Vue 3 / TypeScript
([ADR-0004](docs/adr/0004-technology-stack.md)).

Prerequisites: Node 22, Rust (stable) and the
[Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for
your OS (on Linux also `libasound2-dev` and `libudev-dev`).

```
npm ci
npm run tauri dev    # desktop app with hot reload
scripts/check.sh     # everything that gates a merge
npm run site:dev     # website with hot reload (run npm run site:capture once for screenshots)
npm run site:build   # website, screenshots and tour video into dist-site/
```

### Website, screenshots and video

Everything is generated from three files, so a new feature only has to touch
these:

| File | What to add |
| --- | --- |
| [`site/content.json`](site/content.json) | Feature text and its `status`, use cases, how-to steps. Then run `node scripts/site/readme.mjs` to update the table above. |
| [`site/tour.json`](site/tour.json) | A screenshot scene (`scenes`: page, viewport, optional clicks) or a tour video clip (`video.clips`: clicks, typing and camera moves in the live app). |
| [`site/demo/fixtures.json`](site/demo/fixtures.json) | Demo answers for new engine commands or remote API calls. |

The `Website` workflow deploys to GitHub Pages for every release, built from
the release tag, with its change list and the roadmap; the `Release`
workflow attaches the tour video to every release. The video is recorded
from the real app with a demo engine that keeps songs and lights moving
(`node scripts/site/video.mjs [clip ...]` after `npm run site:build -- --no-video`;
needs ffmpeg). Demo data uses made-up
songs only. Release plan: [docs/ROADMAP.md](docs/ROADMAP.md), process:
[docs/releasing.md](docs/releasing.md).

## License

[MIT](LICENSE). Music, lyrics and artwork are never part of this repository.
