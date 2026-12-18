# Changelog

## [0.2.0](https://github.com/philippsimon/ai-disco/compare/v0.1.0...v0.2.0) (2026-12-18)


### Features

* add event logos and images with tags and priority to the show ([#50](https://github.com/philippsimon/ai-disco/issues/50)) ([c06157d](https://github.com/philippsimon/ai-disco/commit/c06157d24853944b0658e7554e3e3e6a92e76616))
* describe the DMX rig, channels and laser figures for the AI light show ([#39](https://github.com/philippsimon/ai-disco/issues/39)) ([117114f](https://github.com/philippsimon/ai-disco/commit/117114f7dfcf55727671b0f4e124356a2afe5db6)), refs [#31](https://github.com/philippsimon/ai-disco/issues/31)
* preview, approve and refine light scenes per song in a YAML song database ([#48](https://github.com/philippsimon/ai-disco/issues/48)) ([96b5138](https://github.com/philippsimon/ai-disco/commit/96b5138367c8f8edd2a62212759bea0a67e3aecc))
* show karaoke lyrics on screens with song colour palettes ([#49](https://github.com/philippsimon/ai-disco/issues/49)) ([9ef62e9](https://github.com/philippsimon/ai-disco/commit/9ef62e9326743f38e9e9ccc5eebe1ac624f9dda4))


### Bug fixes

* give the release train the permissions of its called workflows ([#55](https://github.com/philippsimon/ai-disco/issues/55)) ([af19309](https://github.com/philippsimon/ai-disco/commit/af1930985a48875742e2796fd62f3a4f5360201b)), refs [#52](https://github.com/philippsimon/ai-disco/issues/52)
* keep the title field in the schema sent to Gemini ([#56](https://github.com/philippsimon/ai-disco/issues/56)) ([4682ac2](https://github.com/philippsimon/ai-disco/commit/4682ac2ae4268d9312ccb6f14c56d2a238a5fa43))
* show music video files in the library ([#61](https://github.com/philippsimon/ai-disco/issues/61)) ([a08b890](https://github.com/philippsimon/ai-disco/commit/a08b890388b0c011180d19eca35c652d5c39b188)), refs [#58](https://github.com/philippsimon/ai-disco/issues/58)


### Documentation

* update the roadmap for v0.2.0 and v0.3.0 ([#63](https://github.com/philippsimon/ai-disco/issues/63)) ([ccc66e3](https://github.com/philippsimon/ai-disco/commit/ccc66e3133bf079a7dcceb33250d69d9a49e5d84)), refs [#37](https://github.com/philippsimon/ai-disco/issues/37)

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
