## 1. Model

- [x] 1.1 ONNX graph of `v1-Small` that points into Meta's weights, checked against PyTorch
- [x] 1.2 Compare the four models on the same songs (quality, CPU time)
- [ ] 1.3 Measure time per song on a real graphics card

## 2. Engine

- [x] 2.1 Download, register and use the WebGPU plugin in the stem worker
- [x] 2.2 Find a suitable graphics card and report it in the stem status
- [x] 2.3 Pre- and post-processing (STFT, 24 kHz log-mel, masks), tested against the reference
- [x] 2.4 GPU option for the other models, CPU when the card fails
- [x] 2.5 Benchmark with one song

## 3. UI

- [x] 3.1 Model cards two by two, greyed out without a graphics card
- [ ] 3.2 Benchmark in the layout the owner picks
- [x] 3.3 Locales, demo fixtures
- [x] 3.4 Site texts and release plan
