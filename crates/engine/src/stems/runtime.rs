//! ONNX Runtime, loaded at run time from the library the app downloads on
//! first use (`ort` with `load-dynamic`, ADR-0012). A model runs on the
//! CPU, on a Mac's GPU and Neural Engine (CoreML) or on the graphics card
//! through ONNX Runtime's WebGPU plugin, a library of its own (#319).

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use ort::session::Session;
use ort::value::Tensor;

use super::dsp::{Input, Net};
use super::worker::Accel;

/// The environment, created once per process from the first library path
/// (ONNX Runtime cannot be loaded twice).
static ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();
static INIT: Mutex<()> = Mutex::new(());

fn environment(
    lib: &Path,
    accel: &Accel,
) -> Result<&'static ort::environment::Environment, String> {
    let _g = INIT.lock().unwrap_or_else(|e| e.into_inner());
    let env = ENV.get_or_init(|| {
        let builder = ort::init_from(lib).map_err(|e| e.to_string())?;
        #[cfg(target_os = "macos")]
        let builder = match accel {
            Accel::CoreMl => builder.with_execution_providers([ort::ep::CoreML::default().build()]),
            _ => builder,
        };
        #[cfg(not(target_os = "macos"))]
        let _ = accel;
        builder
            .with_name("ai-disco-stems")
            .build()
            .map_err(|e| e.to_string())
    });
    env.as_ref().map_err(Clone::clone)
}

/// A model loaded into ONNX Runtime.
pub struct OrtNet {
    session: Session,
    inputs: Vec<String>,
    output: String,
}

impl OrtNet {
    /// Loads the model file with the runtime library `lib` to run on
    /// `accel`; fails when WebGPU finds no graphics card.
    pub fn load(lib: &Path, model: &Path, accel: &Accel) -> Result<Self, String> {
        let env = environment(lib, accel)?;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        // Leave room for audio, waveforms and the UI.
        let threads = threads.saturating_sub(2).max(1);
        let mut builder = Session::builder(env)
            .map_err(|e| e.to_string())?
            .with_intra_threads(threads)
            .map_err(|e| e.to_string())?;
        if let Accel::WebGpu(plugin) = accel {
            env.register_ep_library("webgpu", plugin)
                .map_err(|e| e.to_string())?;
            let device = env
                .devices()
                .find(|d| d.ep().is_ok_and(|n| n.to_lowercase().contains("webgpu")))
                .ok_or("no graphics card found by WebGPU")?;
            // The fast card of a laptop with two.
            let options = [(
                format!("{}.powerPreference", device.ep().unwrap_or_default()),
                "high-performance".to_string(),
            )];
            builder = builder
                .with_devices([device], Some(&options))
                .map_err(|e| e.to_string())?;
        }
        let session = builder.commit_from_file(model).map_err(|e| e.to_string())?;
        let inputs: Vec<String> = session
            .inputs()
            .iter()
            .map(|i| i.name().to_string())
            .collect();
        let output = session
            .outputs()
            .first()
            .map(|o| o.name().to_string())
            .ok_or("model has no output")?;
        Ok(Self {
            session,
            inputs,
            output,
        })
    }
}

impl Net for OrtNet {
    fn run(&mut self, inputs: Vec<Input>) -> Result<Vec<f32>, String> {
        if inputs.len() != self.inputs.len() {
            return Err(format!("model takes {} inputs", self.inputs.len()));
        }
        let mut named = Vec::with_capacity(inputs.len());
        for (name, (values, shape)) in self.inputs.iter().zip(inputs) {
            let t = Tensor::from_array((shape, values)).map_err(|e| e.to_string())?;
            named.push((name.as_str(), t));
        }
        let out = self.session.run(named).map_err(|e| e.to_string())?;
        let (_, data) = out[self.output.as_str()]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        Ok(data.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a fake SCNet (the input four times, a quarter each) through ONNX
    /// Runtime. Needs the runtime library: `ORT_TEST_LIB=/path/libonnxruntime.so`.
    #[test]
    #[ignore = "needs ONNX Runtime (ORT_TEST_LIB)"]
    fn runs_a_model_with_the_downloaded_runtime() {
        let Ok(lib) = std::env::var("ORT_TEST_LIB") else {
            return;
        };
        let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-scnet.onnx");
        let mut net = OrtNet::load(Path::new(&lib), &model, &Accel::Cpu).unwrap();
        let (l, r): (Vec<f32>, Vec<f32>) = (0..600_000)
            .map(|i| ((i as f32 * 0.01).sin() * 0.3, (i as f32 * 0.02).cos() * 0.2))
            .unzip();
        let s = super::super::dsp::separate(
            &mut net,
            super::super::dsp::Kind::SCNET,
            &l,
            &r,
            &mut |_| true,
        )
        .unwrap();
        let mean = l.iter().chain(&r).sum::<f32>() / (2 * l.len()) as f32;
        for i in (0..l.len()).step_by(50_021) {
            let sum: f32 = (0..4).map(|k| s[k][0][i]).sum();
            assert!((sum - (l[i] - mean)).abs() < 1e-3, "{i}: {sum} vs {}", l[i]);
        }
    }
}
