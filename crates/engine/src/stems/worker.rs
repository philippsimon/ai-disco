//! Stem separation in its own process (#271). Running the model takes every
//! core it gets for seconds at a time; in a separate process with the
//! lowest CPU priority it no longer slows down audio, waveforms or the UI,
//! and a crash of ONNX Runtime cannot take the app with it.
//!
//! The app starts itself again with [`ARG`] (see `src-tauri/src/main.rs`),
//! hands the song over as a raw f32 file and reads the sources back the
//! same way. The child reports progress on stdout, one line per segment.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use super::dsp::{self, Net, SeparateError, Sources, SOURCES};
use super::models::ModelId;
use super::Files;

/// First argument that turns the app into a stem worker.
pub const ARG: &str = "--stem-worker";

const PROGRESS: &str = "stems-progress ";
const ERROR: &str = "stems-error ";
/// Exit code when the model cannot be loaded (the file is fetched again).
const EXIT_LOAD: i32 = 2;
/// Exit code when the separation itself failed.
const EXIT_NET: i32 = 3;

/// Why the worker did not deliver sources.
#[derive(Debug)]
pub enum WorkerError {
    /// The caller asked to stop; the child was killed.
    Cancelled,
    /// The model or the runtime library could not be loaded.
    Load(String),
    /// Starting the child, the separation or the file exchange failed.
    Failed(String),
}

/// Where a model runs.
#[derive(Debug, Clone, PartialEq)]
pub enum Accel {
    Cpu,
    /// GPU and Neural Engine of a Mac; the CPU runs what they cannot.
    CoreMl,
    /// The graphics card through ONNX Runtime's plugin library.
    WebGpu(PathBuf),
}

impl Accel {
    const COREML: &str = "coreml";

    fn arg(&self) -> Option<&std::ffi::OsStr> {
        match self {
            Accel::Cpu => None,
            Accel::CoreMl => Some(Self::COREML.as_ref()),
            Accel::WebGpu(p) => Some(p.as_os_str()),
        }
    }

    fn from_arg(arg: &str) -> Self {
        match arg {
            Self::COREML => Accel::CoreMl,
            p => Accel::WebGpu(p.into()),
        }
    }
}

/// Entry point of the child: `app --stem-worker <runtime lib> <model file>
/// <model key> <input> <output> [<accel>]`. Returns the process exit
/// code.
pub fn main(args: &[String]) -> i32 {
    lowest_priority();
    let (args, accel) = match args {
        [rest @ .., a] if args.len() == 6 => (rest, Accel::from_arg(a)),
        _ => (args, Accel::Cpu),
    };
    let [lib, model_file, key, input, output] = args else {
        eprintln!("usage: {ARG} <runtime> <model> <model key> <input> <output> [<accel>]");
        return 64;
    };
    let Some(model) = ModelId::ALL.into_iter().find(|m| m.key() == key) else {
        eprintln!("unknown stem model {key}");
        return 64;
    };
    let mut out = std::io::stdout().lock();
    let mut net = match super::runtime::OrtNet::load(Path::new(lib), Path::new(model_file), &accel)
    {
        Ok(n) => n,
        Err(e) => {
            let _ = writeln!(out, "{ERROR}{e}");
            return EXIT_LOAD;
        }
    };
    serve(
        &mut net,
        model,
        Path::new(input),
        Path::new(output),
        &mut out,
    )
}

/// Separates `input` into `output`, writing progress lines to `out`.
fn serve(
    net: &mut dyn Net,
    model: ModelId,
    input: &Path,
    output: &Path,
    out: &mut dyn Write,
) -> i32 {
    let (l, r) = match read_input(input) {
        Ok(x) => x,
        Err(e) => {
            let _ = writeln!(out, "{ERROR}{e}");
            return EXIT_NET;
        }
    };
    // Loaded: the benchmark tells loading from separating.
    let _ = writeln!(out, "{PROGRESS}0");
    let _ = out.flush();
    // A failed write means the app is gone: stop then.
    let result = dsp::separate(net, model.info().kind, &l, &r, &mut |p| {
        writeln!(out, "{PROGRESS}{p}").is_ok() && out.flush().is_ok()
    });
    match result.map_err(|e| match e {
        SeparateError::Cancelled => "cancelled".to_string(),
        SeparateError::Net(e) => e,
    }) {
        Ok(sources) => match write_output(output, &sources) {
            Ok(()) => 0,
            Err(e) => {
                let _ = writeln!(out, "{ERROR}{e}");
                EXIT_NET
            }
        },
        Err(e) => {
            let _ = writeln!(out, "{ERROR}{e}");
            EXIT_NET
        }
    }
}

/// Lowers the CPU priority of this process as far as it goes.
fn lowest_priority() {
    #[cfg(unix)]
    // SAFETY: setpriority only changes the scheduling of this process.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 19);
    }
    // On Windows the parent starts the child in the idle priority class.
}

/// Runs a separation in a child process started by `command` (the app with
/// [`ARG`] in production). Files are exchanged in `dir`. `progress` gets
/// the done fraction and returns false to stop the child.
#[allow(clippy::too_many_arguments)]
pub(super) fn separate(
    mut command: Command,
    run: &Files,
    model: ModelId,
    dir: &Path,
    left: &[f32],
    right: &[f32],
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Sources, WorkerError> {
    static JOB: AtomicU64 = AtomicU64::new(0);
    let job = JOB.fetch_add(1, Ordering::Relaxed);
    let name = format!("job-{}-{job}", std::process::id());
    let files = JobFiles {
        input: dir.join(format!("{name}.in")),
        output: dir.join(format!("{name}.out")),
    };
    let failed = |e: std::io::Error| WorkerError::Failed(e.to_string());
    std::fs::create_dir_all(dir).map_err(failed)?;
    write_input(&files.input, left, right).map_err(failed)?;
    command
        .arg(&run.lib)
        .arg(&run.model)
        .arg(model.key())
        .arg(&files.input)
        .arg(&files.output)
        .args(run.accel.arg())
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const IDLE_PRIORITY_CLASS: u32 = 0x0000_0040;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(IDLE_PRIORITY_CLASS | CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(failed)?;
    let mut error = None;
    let mut cancelled = false;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if let Some(p) = line.strip_prefix(PROGRESS) {
                if !progress(p.trim().parse().unwrap_or(0.0)) {
                    cancelled = true;
                    let _ = child.kill();
                    break;
                }
            } else if let Some(e) = line.strip_prefix(ERROR) {
                error = Some(e.to_string());
            }
        }
    }
    let status = child.wait().map_err(failed)?;
    if cancelled {
        return Err(WorkerError::Cancelled);
    }
    let error = error.unwrap_or_else(|| format!("stem worker ended with {status}"));
    match status.code() {
        Some(0) => read_output(&files.output, left.len()).map_err(failed),
        Some(EXIT_LOAD) => Err(WorkerError::Load(error)),
        _ => Err(WorkerError::Failed(error)),
    }
}

/// The exchange files of one job, removed when the job ends.
struct JobFiles {
    input: PathBuf,
    output: PathBuf,
}

impl Drop for JobFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.input);
        let _ = std::fs::remove_file(&self.output);
    }
}

fn write_floats(w: &mut impl Write, x: &[f32]) -> std::io::Result<()> {
    let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
    w.write_all(&bytes)
}

fn read_floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// Input file: the left channel, then the right one.
fn write_input(path: &Path, left: &[f32], right: &[f32]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    write_floats(&mut f, left)?;
    write_floats(&mut f, right)?;
    f.flush()
}

fn read_input(path: &Path) -> Result<(Vec<f32>, Vec<f32>), String> {
    let mut x = read_floats(&std::fs::read(path).map_err(|e| e.to_string())?);
    if !x.len().is_multiple_of(2) {
        return Err("input has an odd length".into());
    }
    let r = x.split_off(x.len() / 2);
    Ok((x, r))
}

/// Output file: per source the left channel, then the right one.
fn write_output(path: &Path, sources: &Sources) -> Result<(), String> {
    let tmp = path.with_extension("part");
    let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
    for [l, r] in sources {
        write_floats(&mut f, l).map_err(|e| e.to_string())?;
        write_floats(&mut f, r).map_err(|e| e.to_string())?;
    }
    f.flush().map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn read_output(path: &Path, len: usize) -> std::io::Result<Sources> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut bytes)?;
    let x = read_floats(&bytes);
    if x.len() != SOURCES * 2 * len {
        return Err(std::io::Error::other(
            "stem worker output has the wrong size",
        ));
    }
    Ok(x.chunks(2 * len)
        .map(|s| [s[..len].to_vec(), s[len..].to_vec()])
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives every source a quarter of the mix (as in the dsp tests).
    struct Quarter;
    impl Net for Quarter {
        fn run(&mut self, mut inputs: Vec<dsp::Input>) -> Result<Vec<f32>, String> {
            let input = inputs.swap_remove(0).0;
            let mut out = Vec::with_capacity(input.len() * SOURCES);
            for _ in 0..SOURCES {
                out.extend(input.iter().map(|v| v / SOURCES as f32));
            }
            Ok(out)
        }
    }

    fn files() -> Files {
        Files {
            lib: "lib".into(),
            model: "model".into(),
            accel: Accel::Cpu,
        }
    }

    #[test]
    fn accel_survives_the_command_line() {
        assert_eq!(Accel::Cpu.arg(), None);
        for a in [Accel::CoreMl, Accel::WebGpu("/x/webgpu.dll".into())] {
            assert_eq!(Accel::from_arg(a.arg().unwrap().to_str().unwrap()), a);
        }
    }

    const CHILD: &str = "AI_DISCO_STEM_TEST_CHILD";

    /// The child side when this test binary is started as a worker by the
    /// tests below; does nothing in a normal test run.
    #[test]
    fn child_entry() {
        let Ok(mode) = std::env::var(CHILD) else {
            return;
        };
        let args: Vec<String> = std::env::args().collect();
        let at = args.iter().position(|a| a == "--").unwrap();
        let [_, _, key, input, output] = &args[at + 1..] else {
            panic!("args")
        };
        let model = ModelId::ALL.into_iter().find(|m| m.key() == key).unwrap();
        if mode == "load-error" {
            println!("{ERROR}no such model");
            std::process::exit(EXIT_LOAD);
        }
        if mode == "slow" {
            println!("{PROGRESS}0.1");
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
        let code = serve(
            &mut Quarter,
            model,
            Path::new(input),
            Path::new(output),
            &mut std::io::stdout(),
        );
        std::process::exit(code);
    }

    fn child(mode: &str) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args([
            "--exact",
            "stems::worker::tests::child_entry",
            "--nocapture",
            "--",
        ])
        .env(CHILD, mode);
        c
    }

    fn song() -> (Vec<f32>, Vec<f32>) {
        let n = 44_100 * 3;
        let l = (0..n).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
        let r = (0..n).map(|i| (i as f32 * 0.013).cos() * 0.4).collect();
        (l, r)
    }

    #[test]
    fn a_child_process_separates_the_song() {
        let dir = tempfile::tempdir().unwrap();
        let (l, r) = song();
        let mut seen = Vec::new();
        let sources = separate(
            child("ok"),
            &files(),
            ModelId::Scnet,
            dir.path(),
            &l,
            &r,
            &mut |p| {
                seen.push(p);
                true
            },
        )
        .unwrap();
        assert_eq!(sources.len(), SOURCES);
        assert!(
            seen.last().is_some_and(|p| (*p - 1.0).abs() < 1e-9),
            "{seen:?}"
        );
        for i in (0..l.len()).step_by(997) {
            let sum: f32 = sources.iter().map(|s| s[0][i]).sum();
            assert!((sum - l[i]).abs() < 1e-3, "left {i}: {sum} vs {}", l[i]);
            let sum: f32 = sources.iter().map(|s| s[1][i]).sum();
            assert!((sum - r[i]).abs() < 1e-3, "right {i}");
        }
        // The exchange files are gone.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_load_error_and_a_stop_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let (l, r) = song();
        let run = |mode: &str, go: bool| {
            separate(
                child(mode),
                &files(),
                ModelId::Scnet,
                dir.path(),
                &l,
                &r,
                &mut |_| go,
            )
        };
        assert!(
            matches!(run("load-error", true), Err(WorkerError::Load(e)) if e == "no such model")
        );
        let started = std::time::Instant::now();
        assert!(matches!(run("slow", false), Err(WorkerError::Cancelled)));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "child was not killed"
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
