## 1. Engine

- [x] 1.1 `stems/dsp.rs`: segmenting, STFT/iSTFT, SCNet and Demucs contracts, tests with a fake network
- [x] 1.2 `stems/models.rs`: model catalogue, ONNX Runtime downloads per platform, fetch with SHA-256, unpack
- [x] 1.3 `stems/runtime.rs`: ONNX Runtime loaded at run time (CoreML on macOS), test with the real runtime (`ORT_TEST_LIB`)
- [x] 1.4 `stems/store.rs`: Opus cache with size limit, tests
- [x] 1.5 Worker, settings, status, `deck_stem`, attach to decks; mixer stem gains; tests
- [ ] 1.6 Stem waveforms for the coloured lanes
- [ ] 1.7 Pin the SHA-256 of the HT-Demucs download

## 2. Desktop (pictures first)

- [ ] 2.1 Stem settings (draft C)
- [ ] 2.2 Deck stem buttons and stem-coloured waves; remove the "Vocals off" button
- [ ] 2.3 Texts in all locales, tests, website feature
