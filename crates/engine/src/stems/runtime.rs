//! ONNX Runtime, loaded at run time from the library the app downloads on
//! first use (`ort` with `load-dynamic`, ADR-0012). On macOS the CoreML
//! execution provider (GPU and Neural Engine) is tried first; everywhere
//! the CPU runs what it cannot.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use ort::session::Session;
use ort::value::Tensor;

use super::dsp::Net;

/// The environment, created once per process from the first library path
/// (ONNX Runtime cannot be loaded twice).
static ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();
static INIT: Mutex<()> = Mutex::new(());

fn environment(lib: &Path) -> Result<&'static ort::environment::Environment, String> {
    let _g = INIT.lock().unwrap_or_else(|e| e.into_inner());
    let env = ENV.get_or_init(|| {
        let builder = ort::init_from(lib).map_err(|e| e.to_string())?;
        #[cfg(target_os = "macos")]
        let builder = builder.with_execution_providers([ort::ep::CoreML::default().build()]);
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
    input: String,
    output: String,
}

impl OrtNet {
    /// Loads the model file with the runtime library `lib`.
    pub fn load(lib: &Path, model: &Path) -> Result<Self, String> {
        let env = environment(lib)?;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        // Leave room for audio, waveforms and the UI.
        let threads = threads.saturating_sub(2).max(1);
        let session = Session::builder(env)
            .map_err(|e| e.to_string())?
            .with_intra_threads(threads)
            .map_err(|e| e.to_string())?
            .commit_from_file(model)
            .map_err(|e| e.to_string())?;
        let input = session
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .ok_or("model has no input")?;
        let output = session
            .outputs()
            .first()
            .map(|o| o.name().to_string())
            .ok_or("model has no output")?;
        Ok(Self {
            session,
            input,
            output,
        })
    }
}

impl Net for OrtNet {
    fn run(&mut self, input: Vec<f32>, shape: &[usize]) -> Result<Vec<f32>, String> {
        let t = Tensor::from_array((shape.to_vec(), input)).map_err(|e| e.to_string())?;
        let out = self
            .session
            .run(ort::inputs![self.input.as_str() => t])
            .map_err(|e| e.to_string())?;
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
        let mut net = OrtNet::load(Path::new(&lib), &model).unwrap();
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
