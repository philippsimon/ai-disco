"""Builds crates/engine/src/stems/assets/stem-fission-v1-small.onnx.gz (#319).

The network of Stem Fission v1-Small without its STFT, resampling and mel
spectrogram (crates/engine/src/stems/fission.rs does those), as an ONNX graph
whose weights point into Meta's own .pt files: a .pt file is an uncompressed
zip, so every tensor is a byte range of it. The app ships only the graph.

Run with 16 GB of RAM, Python 3.12 or later:
  git clone https://github.com/facebookresearch/stem-fission   (68b464e)
  pip install torch==2.16.0 torchaudio==2.11.1 onnx==1.24.0 onnxscript==0.7.2 onnxruntime==1.32.0
  python export-stem-fission.py <checkout> <folder with the two .pt files> <out.onnx.gz>
"""

import gzip
import io
import math
import struct
import sys
import zipfile
from pathlib import Path

import numpy as np
import onnx
import torch
import torch.nn.functional as F
from torch import nn

checkout, weights, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
sys.path.insert(0, checkout)
from stem_fission import encoder as E  # noqa: E402
from stem_fission import separator as S  # noqa: E402
from stem_fission.models import MODELS  # noqa: E402

FILES = {
    "enc.": "stem-fission-v1-Small-encoder-da2aaa09.pt",
    "sep.": "stem-fission-v1-Small-separator-967e9642.pt",
}
FRAMES = 801  # 8 s


# ONNX has no complex tensors: rotary embeddings as (cos, sin) pairs.
def rotary_embedding(angles):
    return torch.stack((angles.cos(), angles.sin()), -1)


def apply_rotary(x, rotary):
    pairs = x.unflatten(-1, (-1, 2))
    a, b, cos, sin = pairs[..., 0], pairs[..., 1], rotary[..., 0], rotary[..., 1]
    return torch.stack((a * cos - b * sin, a * sin + b * cos), -1).flatten(-2)


for module in (E, S):
    module.rotary_embedding, module.apply_rotary = rotary_embedding, apply_rotary


# Batch entries do not mix, so big steps run on slices: that halves the memory.
def sliced(fn, parts, dim):
    def forward(self, x, *args):
        n = x.shape[dim]
        size = math.ceil(n / parts)
        return torch.cat([fn(self, x.narrow(dim, i, min(size, n - i)), *args) for i in range(0, n, size)], dim)

    return forward


attention = F.scaled_dot_product_attention


def sliced_attention(q, k, v, attn_mask=None):
    n = q.shape[0]
    parts = max(1, min(n, math.ceil(n * q.shape[1] * q.shape[2] * k.shape[2] / 5e7)))
    size = math.ceil(n / parts)
    slices = [slice(i, i + size) for i in range(0, n, size)]
    return torch.cat([attention(q[s], k[s], v[s], attn_mask=attn_mask) for s in slices])


F.scaled_dot_product_attention = sliced_attention
S.SpectralAttention.forward = sliced(S.SpectralAttention.forward, 16, 1)
S.TransformerBlock.forward = sliced(S.TransformerBlock.forward, 8, 0)


class Network(nn.Module):
    def __init__(self):
        super().__init__()
        spec = MODELS["v1-Small"]
        self.enc = E.AudioEncoder(spec.encoder)
        self.sep = S.Separator(spec.separator)

    def forward(self, spec, mel):
        features = self.enc._interpolate(self.enc._encode(mel), FRAMES - 1)
        features = F.layer_norm(features, (E.FEATURE_DIM,))
        strides = (1, *self.sep.config.strides)
        residuals = [adapter(features[:, ::stride]) for adapter, stride in zip(self.sep.adapters, strides)]
        return self.sep._transform(spec, residuals, None)


def tensor_ranges(path):
    """Offset and length in the file of every tensor of a checkpoint."""
    state = torch.load(path, weights_only=True, map_location="cpu", mmap=True)
    by_size, ranges = {}, {}
    with open(path, "rb") as raw:
        for entry in zipfile.ZipFile(path).infolist():
            if "/data/" in entry.filename:
                assert entry.compress_type == zipfile.ZIP_STORED
                raw.seek(entry.header_offset + 26)
                name, extra = struct.unpack("<HH", raw.read(4))
                by_size.setdefault(entry.file_size, []).append(entry.header_offset + 30 + name + extra)
        for key, tensor in state.items():
            assert tensor.dtype == torch.float32 and tensor.is_contiguous()
            data = tensor.numpy().tobytes()
            skip = tensor.storage_offset() * 4
            for start in by_size[tensor.untyped_storage().nbytes()]:
                raw.seek(start + skip)
                if raw.read(len(data)) == data:
                    ranges[key] = (start + skip, len(data), tuple(tensor.shape))
                    break
            else:
                raise SystemExit(f"{key} not found in {path}")
    return ranges


network = Network()
for prefix, module in (("enc.", network.enc), ("sep.", network.sep)):
    module.load_state_dict(torch.load(weights / FILES[prefix], weights_only=True, map_location="cpu"))
network = network.float().eval().requires_grad_(False)
example = (torch.randn(1, 4, FRAMES, S.N_FREQS), torch.randn(1, FRAMES - 1, E.N_MELS))
program = torch.onnx.export(
    network, example, input_names=["spec", "mel"], output_names=["masks"], dynamo=True, optimize=False, opset_version=20
)
model = program.model_proto

ranges = {prefix: tensor_ranges(weights / name) for prefix, name in FILES.items()}
for tensor in model.graph.initializer:
    prefix, key = tensor.name[:4], tensor.name[4:]
    offset, length, shape = ranges[prefix][key]
    assert tuple(tensor.dims) == shape
    tensor.ClearField("raw_data")
    del tensor.external_data[:]
    tensor.data_location = onnx.TensorProto.EXTERNAL
    for name, value in (("location", FILES[prefix]), ("offset", offset), ("length", length)):
        tensor.external_data.add(key=name, value=str(value))

# Names and notes of the exporter are most of the file.
del model.graph.value_info[:], model.metadata_props[:], model.graph.metadata_props[:]
for item in (*model.graph.node, *model.graph.initializer, *model.graph.input, *model.graph.output):
    item.doc_string = ""
    del item.metadata_props[:]
for node in model.graph.node:
    node.name = ""

buffer = io.BytesIO()
with gzip.GzipFile(fileobj=buffer, mode="wb", compresslevel=9, mtime=0) as f:
    f.write(model.SerializeToString(deterministic=True))
out.write_bytes(buffer.getvalue())

# The graph with Meta's files next to it gives what PyTorch gives.
graph = weights / "stem-fission-v1-small.onnx"
graph.write_bytes(gzip.decompress(out.read_bytes()))
import onnxruntime  # noqa: E402

options = onnxruntime.SessionOptions()
options.enable_cpu_mem_arena = False
session = onnxruntime.InferenceSession(graph, options, providers=["CPUExecutionProvider"])
got = session.run(None, {"spec": example[0].numpy(), "mel": example[1].numpy()})[0]
with torch.inference_mode():
    want = network(*example).numpy()
error = np.abs(got - want).max() / np.abs(want).max()
print(f"{out}: {out.stat().st_size} bytes, relative error {error:.1e}")
assert error < 1e-4
