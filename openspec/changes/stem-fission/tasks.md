## 1. Model

- [x] 1.1 ONNX export of `v1-Small`, checked against PyTorch on the CPU
- [ ] 1.2 fp16 export, checked against fp32
- [ ] 1.3 Host the file and pin its SHA-256
- [ ] 1.4 Measure time per song and VRAM on a real GPU

## 2. Engine

- [ ] 2.1 Download, register and use the WebGPU plugin in the stem worker
- [ ] 2.2 Find a suitable GPU and report it in the stem status
- [ ] 2.3 Pre- and post-processing (STFT, 24 kHz log-mel, masks) with tests

## 3. UI

- [ ] 3.1 Model card in the layout the owner picks, greyed out without a GPU
- [ ] 3.2 Locales, demo fixtures, site texts
