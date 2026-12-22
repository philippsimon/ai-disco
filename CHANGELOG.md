# Changelog

## [0.7.1](https://github.com/philippsimon/ai-disco/compare/v0.7.0...v0.7.1) (2026-12-22)

### Bug fixes

* **engine:** decks get their cached stems at once ([#307](https://github.com/philippsimon/ai-disco/pull/307))
* headphones hear the deck's gain, EQ, filter and stems ([#311](https://github.com/philippsimon/ai-disco/pull/311))
* SYNC lines up bars, downbeat on downbeat ([#309](https://github.com/philippsimon/ai-disco/pull/309))

## [0.7.0](https://github.com/philippsimon/ai-disco/compare/v0.6.0...v0.7.0) (2026-12-21)

### Features

* stem filter on the filter knob of each deck ([#298](https://github.com/philippsimon/ai-disco/pull/298))
* **library:** library tab with folder tree, stem model column and right-click re-split ([#299](https://github.com/philippsimon/ai-disco/pull/299))

### Bug fixes

* **ui:** keep the song overview when the live waves are hidden ([#282](https://github.com/philippsimon/ai-disco/pull/282))
* **desktop:** always show the stem buttons, greyed out until ready ([#296](https://github.com/philippsimon/ai-disco/pull/296))

### Documentation

* release 0.7.0 with the stem filter, pinned checksums in 0.8.0 ([#302](https://github.com/philippsimon/ai-disco/pull/302))

## [0.6.0](https://github.com/philippsimon/ai-disco/compare/v0.5.0...v0.6.0) (2026-12-20)

### Features

* **engine:** separate the whole library into stems after the playlist ([#281](https://github.com/philippsimon/ai-disco/pull/281))
* stems per deck (vocals, melody, bass, drums) ([#268](https://github.com/philippsimon/ai-disco/pull/268))
* **desktop:** load-next button in the compact deck layout ([#267](https://github.com/philippsimon/ai-disco/pull/267))
* play decks and mixer from the Inpulse 200 MK2 ([#266](https://github.com/philippsimon/ai-disco/pull/266))
* hot cue pads and AI hot cues ([#265](https://github.com/philippsimon/ai-disco/pull/265))
* **playlist:** follow the decks when the song changes ([#259](https://github.com/philippsimon/ai-disco/pull/259))
* **site:** tour video recorded live in the app ([#252](https://github.com/philippsimon/ai-disco/pull/252))

### Bug fixes

* **stems:** separate a song only once, whatever model made its stems ([#293](https://github.com/philippsimon/ai-disco/pull/293))
* **engine:** switch stems from the Inpulse 200 pads ([#294](https://github.com/philippsimon/ai-disco/pull/294))
* **desktop:** stem buttons in their own row ([#289](https://github.com/philippsimon/ai-disco/pull/289))
* **desktop:** icons instead of text in the top bar ([#285](https://github.com/philippsimon/ai-disco/pull/285))
* **desktop:** side tabs reach up to the top bar in the compact layout ([#287](https://github.com/philippsimon/ai-disco/pull/287))
* **ui:** keep hover tooltips inside the window ([#283](https://github.com/philippsimon/ai-disco/pull/283))
* **playlists:** never drop songs when the last session is restored ([#277](https://github.com/philippsimon/ai-disco/pull/277))
* **app:** log to ai-disco.log and save the session when the window closes ([#275](https://github.com/philippsimon/ai-disco/pull/275))
* **engine:** separate stems in a low-priority child process ([#272](https://github.com/philippsimon/ai-disco/pull/272))
* **decks:** crossfader like on a DJ mixer, deck letters in the playlist ([#263](https://github.com/philippsimon/ai-disco/pull/263))
* **decks:** smooth tempo fader that stretches the waveform ([#256](https://github.com/philippsimon/ai-disco/pull/256))
* **decks:** level meter, EQ and filter for YouTube songs ([#257](https://github.com/philippsimon/ai-disco/pull/257))
* **playlists:** keep saving the session when Windows holds the file ([#264](https://github.com/philippsimon/ai-disco/pull/264))

## [0.5.0](https://github.com/philippsimon/ai-disco/compare/v0.4.0...v0.5.0) (2026-12-20)

### Features

* song overview with parts and hot cues 1-4 (#243) ([#248](https://github.com/philippsimon/ai-disco/pull/248))
* DJ mixer with EQ, filter, volumes, headphone mix and level meters (#242) ([#247](https://github.com/philippsimon/ai-disco/pull/247))
* **desktop:** decks as full DJ players with tempo, gain, sync, CUE and crossfader ([#241](https://github.com/philippsimon/ai-disco/pull/241))
* **playlists:** resume the playlist and playing position after a restart ([#239](https://github.com/philippsimon/ai-disco/pull/239))
* **control:** support the Hercules DJControl Inpulse 200 MK2 ([#236](https://github.com/philippsimon/ai-disco/pull/236))

### Documentation

* release DJ decks, mixer and song overview with 0.5.0 ([#250](https://github.com/philippsimon/ai-disco/pull/250))
* evaluate stem separation models (ADR-0012) ([#246](https://github.com/philippsimon/ai-disco/pull/246))

## [0.4.0](https://github.com/philippsimon/ai-disco/compare/v0.3.0...v0.4.0) (2026-12-19)

### Features

* **waveform:** use partial analysis results live in the deck waveform and the lights ([#234](https://github.com/philippsimon/ai-disco/pull/234))
* **playlist:** allow a song more than once in the playlist ([#232](https://github.com/philippsimon/ai-disco/pull/232))
* **lights:** slider per lamp and group from in time to ambience ([#233](https://github.com/philippsimon/ai-disco/pull/233))
* **desktop:** search the library by tags like youtube or video ([#231](https://github.com/philippsimon/ai-disco/pull/231))
* **youtube:** YouTube songs in the library, YouTube sign-in, and YouTube playback fixes ([#224](https://github.com/philippsimon/ai-disco/pull/224))
* **library:** choose the music folder in Settings > Library ([#211](https://github.com/philippsimon/ai-disco/pull/211))
* **library:** pre-listen to library songs on the headphones ([#204](https://github.com/philippsimon/ai-disco/pull/204))
* install updates in the app on Windows and Linux after confirmation ([#202](https://github.com/philippsimon/ai-disco/pull/202))
* fixed decks A and B with level and crossfader ([#199](https://github.com/philippsimon/ai-disco/pull/199))
* drag and drop in the playlist, no text selection, settings fixes ([#191](https://github.com/philippsimon/ai-disco/pull/191))
* guests pick their wish from search suggestions, with a kiosk mode ([#186](https://github.com/philippsimon/ai-disco/pull/186))
* find and buy links for guest wishes not in the library ([#178](https://github.com/philippsimon/ai-disco/pull/178))
* **youtube:** YouTube links as songs with tapped beats and ahead-of-time analysis ([#185](https://github.com/philippsimon/ai-disco/pull/185))
* waveform of both decks with beat markers and background analysis ([#182](https://github.com/philippsimon/ai-disco/pull/182))
* **lights:** find fixtures by RDM and patch them automatically ([#179](https://github.com/philippsimon/ai-disco/pull/179))

### Bug fixes

* **lights:** group editor below the device table, Hue lamps as members ([#226](https://github.com/philippsimon/ai-disco/pull/226))
* **lights:** Lights tab with live/preview, pick Hue lamps, soft style and Hue fades ([#215](https://github.com/philippsimon/ai-disco/pull/215))
* **desktop:** guest wishes as a tab, icon tabs with tooltips ([#213](https://github.com/philippsimon/ai-disco/pull/213))
* deck waveforms are always shown ([#209](https://github.com/philippsimon/ai-disco/pull/209))
* **ui:** hide the hold-for-the-moment button for now ([#210](https://github.com/philippsimon/ai-disco/pull/210))
* beats follow tempo changes instead of one even grid ([#200](https://github.com/philippsimon/ai-disco/pull/200))
* keep the window responsive and quit cleanly when it closes ([#192](https://github.com/philippsimon/ai-disco/pull/192))

### Documentation

* **roadmap:** add library pre-listening to v0.4.0 ([#205](https://github.com/philippsimon/ai-disco/pull/205))
* defer pro video output and stem separation ([#176](https://github.com/philippsimon/ai-disco/pull/176))

## [0.3.0](https://github.com/philippsimon/ai-disco/compare/v0.2.0...v0.3.0) (2026-12-19)

### Features

* **lights:** rig templates for typical mobile-DJ setups ([#159](https://github.com/philippsimon/ai-disco/pull/159))
* pre-listen on headphones through a second output ([#168](https://github.com/philippsimon/ai-disco/pull/168))
* named light presets instead of blackout, lights stay on in music pauses ([#69](https://github.com/philippsimon/ai-disco/pull/69))
* **lights:** play the show on Philips Hue lamps ([#155](https://github.com/philippsimon/ai-disco/pull/155))
* watched library folders, missing genre/year from MusicBrainz, duplicates ([#142](https://github.com/philippsimon/ai-disco/pull/142))
* sound-to-light for unanalysed songs and line-in ([#163](https://github.com/philippsimon/ai-disco/pull/163))
* switch the lead vocals off for karaoke ([#154](https://github.com/philippsimon/ai-disco/pull/154))
* read the dance floor and rescue an emptying one ([#165](https://github.com/philippsimon/ai-disco/pull/165))
* let guests vote for upcoming songs and react to the playing one ([#158](https://github.com/philippsimon/ai-disco/pull/158))
* remember played songs and learn floor fillers for planning ([#150](https://github.com/philippsimon/ai-disco/pull/150))
* save and reuse playlists and event templates ([#130](https://github.com/philippsimon/ai-disco/pull/130))
* plan the evening in phases with their own mood and energy ([#147](https://github.com/philippsimon/ai-disco/pull/147))
* replan the upcoming songs live for the crowd ([#133](https://github.com/philippsimon/ai-disco/pull/133))
* never go silent: output watchdog, skip broken songs, keep playing ([#151](https://github.com/philippsimon/ai-disco/pull/151))
* start crossfades on a phrase and match the tempo ([#141](https://github.com/philippsimon/ai-disco/pull/141))
* **lights:** point moving heads at calibrated targets ([#145](https://github.com/philippsimon/ai-disco/pull/145))
* **lights:** live buttons for blinder, strobe, colour hits and blackout ([#161](https://github.com/philippsimon/ai-disco/pull/161))
* notice when a new release is out ([#156](https://github.com/philippsimon/ai-disco/pull/156))
* add venue volume rules with quiet hours and a level warning ([#137](https://github.com/philippsimon/ai-disco/pull/137))
* start songs after silence and mix out before fade-outs ([#132](https://github.com/philippsimon/ai-disco/pull/132))
* normalise loudness of every song and limit master peaks ([#129](https://github.com/philippsimon/ai-disco/pull/129))
* **lights:** blackout watchdog, flash limit and beam zones ([#138](https://github.com/philippsimon/ai-disco/pull/138))
* do-not-play list and content filters for the event ([#139](https://github.com/philippsimon/ai-disco/pull/139))
* phone pages survive party Wi-Fi and the app answers as ai-disco.local ([#136](https://github.com/philippsimon/ai-disco/pull/136))
* **lights:** time fog and haze machines for lasers and beams ([#127](https://github.com/philippsimon/ai-disco/pull/127))
* first-run setup guide and demo mode ([#148](https://github.com/philippsimon/ai-disco/pull/148))
* **lights:** library of proven light looks for party rigs ([#135](https://github.com/philippsimon/ai-disco/pull/135))
* pre-event check prepares the playlist and tests the rig ([#131](https://github.com/philippsimon/ai-disco/pull/131))
* projection mapping by dragging screen corners ([#149](https://github.com/philippsimon/ai-disco/pull/149))
* live camera on the screens with beat-synced effects ([#143](https://github.com/philippsimon/ai-disco/pull/143))
* AI VJ mixes loops from a visuals folder on the beat ([#140](https://github.com/philippsimon/ai-disco/pull/140))
* guest dedications on the screens after DJ approval ([#134](https://github.com/philippsimon/ai-disco/pull/134))
* now-playing, wish QR, info and countdown overlays on the screens ([#128](https://github.com/philippsimon/ai-disco/pull/128))
* show song tempos in the playlist ([#68](https://github.com/philippsimon/ai-disco/pull/68))
* preview all video screens in a closable window ([#109](https://github.com/philippsimon/ai-disco/pull/109))
* plan an AI playlist without an occasion ([#78](https://github.com/philippsimon/ai-disco/pull/78))
* group fixtures so each group plays its own synced effects ([#64](https://github.com/philippsimon/ai-disco/pull/64))
* redesign the desktop UI with a music view and one settings menu ([#67](https://github.com/philippsimon/ai-disco/pull/67))

### Documentation

* put the light idea features into the v0.3.0 roadmap ([#175](https://github.com/philippsimon/ai-disco/pull/175))
* list remote, library and update features in 0.3.0 ([#173](https://github.com/philippsimon/ai-disco/pull/173))
* put the AI playlist and event features on the 0.3.0 roadmap ([#172](https://github.com/philippsimon/ai-disco/pull/172))
* plan app, library and remote ideas for 0.3.0 ([#152](https://github.com/philippsimon/ai-disco/pull/152))
* ADR-0009 streaming sources besides Amazon Music ([#144](https://github.com/philippsimon/ai-disco/pull/144))
* put the release check fix into the v0.3.0 roadmap ([#146](https://github.com/philippsimon/ai-disco/pull/146))
* plan the accepted ideas into v0.3.0 and v0.4.0 ([#126](https://github.com/philippsimon/ai-disco/pull/126))

## [0.2.0](https://github.com/philippsimon/ai-disco/compare/v0.1.0...v0.2.0) (2026-12-18)

### Features

* preview, approve and refine light scenes per song in a YAML song database ([#48](https://github.com/philippsimon/ai-disco/pull/48))
* add event logos and images with tags and priority to the show ([#50](https://github.com/philippsimon/ai-disco/pull/50))
* show karaoke lyrics on screens with song colour palettes ([#49](https://github.com/philippsimon/ai-disco/pull/49))
* describe the DMX rig, channels and laser figures for the AI light show ([#39](https://github.com/philippsimon/ai-disco/pull/39))

### Bug fixes

* show where moving heads point in the light preview; pars no longer sway ([#59](https://github.com/philippsimon/ai-disco/pull/59))
* show music video files in the library ([#61](https://github.com/philippsimon/ai-disco/pull/61))
* keep the title field in the schema sent to Gemini ([#56](https://github.com/philippsimon/ai-disco/pull/56))
* give the release train the permissions of its called workflows ([#55](https://github.com/philippsimon/ai-disco/pull/55))

### Documentation

* update the roadmap for v0.2.0 and v0.3.0 ([#63](https://github.com/philippsimon/ai-disco/pull/63))

## 0.1.0 (2026-12-18)


### Features

* add a release plan and ship small releases automatically ([#38](https://github.com/philippsimon/ai-disco/issues/38)) ([19b4e67](https://github.com/philippsimon/ai-disco/commit/19b4e672ef74aabae6c9de40b891dab1ac0b50f5))
* add AI playlist planning ([#17](https://github.com/philippsimon/ai-disco/issues/17)) ([ab92621](https://github.com/philippsimon/ai-disco/commit/ab92621ed8b97d9fd26134d2ffd566e61a70f258))
* add app skeleton (Tauri 2, Rust engine, Vue 3) ([#8](https://github.com/philippsimon/ai-disco/issues/8)) ([afd47bc](https://github.com/philippsimon/ai-disco/commit/afd47bc19f3facf89fe0b3acdee30b60fa5ea9b8)), refs [#2](https://github.com/philippsimon/ai-disco/issues/2)
* add guest wishes ([#20](https://github.com/philippsimon/ai-disco/issues/20)) ([0b10405](https://github.com/philippsimon/ai-disco/commit/0b10405369b3345d98e439a798f1e6e1b2859c6f))
* add lyric light cues ([#22](https://github.com/philippsimon/ai-disco/issues/22)) ([6e09714](https://github.com/philippsimon/ai-disco/commit/6e09714f4e59e4df8139b8fefe8150ce4563b88e))
* add music library, player and automatic crossfades ([#11](https://github.com/philippsimon/ai-disco/issues/11)) ([c9a07d9](https://github.com/philippsimon/ai-disco/commit/c9a07d98ff0b828d5ddc73ad8d5c7817966130e2))
* add password-protected phone remote ([#13](https://github.com/philippsimon/ai-disco/issues/13)) ([37621cd](https://github.com/philippsimon/ai-disco/commit/37621cdf6f107a84b894380c065ae7bcd78db9db))
* add track analysis and DMX light show ([#15](https://github.com/philippsimon/ai-disco/issues/15)) ([8d25f9d](https://github.com/philippsimon/ai-disco/commit/8d25f9d3ee7e542ea48a14cdbd345283108548fd))
* let the DJ choose Claude, Gemini or a local Ollama model ([#34](https://github.com/philippsimon/ai-disco/issues/34)) ([b776b97](https://github.com/philippsimon/ai-disco/commit/b776b97edbf78af7aad06892cf5618e1e7706c1c))
* read the crowd's mood from the webcam ([#25](https://github.com/philippsimon/ai-disco/issues/25)) ([5bc727d](https://github.com/philippsimon/ai-disco/commit/5bc727d3739c4b95e06cc1708995e9bbf22477bc))
* show music videos and visuals on one or many screens ([#23](https://github.com/philippsimon/ai-disco/issues/23)) ([47d7b58](https://github.com/philippsimon/ai-disco/commit/47d7b58db3d142f3f5ef7a0a7fb2058348f62656))
* translate app and website into six languages ([#30](https://github.com/philippsimon/ai-disco/issues/30)) ([3e3bade](https://github.com/philippsimon/ai-disco/commit/3e3bade1fb6522e591f0b5a0a255912e49301513))


### Documentation

* accept ADR-0005 for Claude, Gemini and Ollama playlist providers ([#28](https://github.com/philippsimon/ai-disco/issues/28)) ([ed889eb](https://github.com/philippsimon/ai-disco/commit/ed889eb59c760ed18591ee0dde73baf732dccef8))
* add marketing README, project website and release tour video ([#16](https://github.com/philippsimon/ai-disco/issues/16)) ([daab762](https://github.com/philippsimon/ai-disco/commit/daab762b6117c18b6491fd21eaaa3c4285fbf02d))
* **adr:** accept Tauri 2 + Rust + Vue 3 as the stack ([8d60701](https://github.com/philippsimon/ai-disco/commit/8d6070118c9b72fb25c04893fb7493a8a08c800c))
* **adr:** decide the technology stack (Tauri 2 + Rust + Vue 3) ([7e88af3](https://github.com/philippsimon/ai-disco/commit/7e88af35ad4055c712e7efb46eb9111a5b19935e))
* **adr:** propose the technology stack ([68aaedf](https://github.com/philippsimon/ai-disco/commit/68aaedfd0dd68c2c52ededa0a08efe23a70e6686))
