use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use image::{RgbImage, RgbaImage};
use lexique_storage::{OcrEngineId, OcrPreferences, OnnxExecutionProvider};
use ort::{
    environment::Environment,
    ep,
    session::{Session, builder::GraphOptimizationLevel},
    value::{Tensor, ValueType},
};
use tokio::task::AbortHandle;
use tokio_util::sync::CancellationToken;

use super::{
    manager::{OcrError, OcrErrorCode, OcrProvider, OcrProviderFuture, OcrProviderOutput},
    model_manager,
    onnx_pipeline::{
        CtcCharset, DbNetParams, DetInput, RecognizedBox, cls_preprocess, cls_should_rotate_180,
        ctc_greedy_decode, dbnet_extract_boxes, det_preprocess, perspective_crop,
        rec_preprocess_batch, rgba_to_rgb_white_bg, sort_and_join_boxes,
    },
};

pub const SWITCH_UNLOAD_DELAY: Duration = Duration::from_secs(30);
pub const DEFAULT_IDLE_TIMEOUT_MINUTES: u32 = 10;

const CLS_BATCH_SIZE: usize = 6;
const REC_BATCH_SIZE: usize = 6;
const CLS_THRESH: f32 = 0.9;
const MIN_TEXT_SCORE: f32 = 0.3;
const DEFAULT_CLS_H: usize = 48;
const DEFAULT_CLS_W: usize = 192;
const DEFAULT_REC_H: usize = 48;
const MIN_REC_W: usize = 320;
const MAX_REC_W: usize = 2048;

struct LoadedOrtEnvironment {
    runtime_path: PathBuf,
    env: Environment,
    replaced: bool,
}

static ORT_ENV: Mutex<Option<LoadedOrtEnvironment>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Eq)]
enum OrtEnvDecision {
    Init,
    Reuse,
    RestartRequired { loaded_path: PathBuf },
}

fn normalize_runtime_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn decide_ort_env(loaded: Option<(&Path, bool)>, requested_path: &Path) -> OrtEnvDecision {
    match loaded {
        None => OrtEnvDecision::Init,
        Some((loaded_path, replaced)) => {
            if replaced || loaded_path != requested_path {
                OrtEnvDecision::RestartRequired {
                    loaded_path: loaded_path.to_path_buf(),
                }
            } else {
                OrtEnvDecision::Reuse
            }
        }
    }
}

pub fn is_runtime_loaded() -> bool {
    ORT_ENV.lock().ok().is_some_and(|guard| guard.is_some())
}

pub fn mark_runtime_replaced() {
    if let Ok(mut guard) = ORT_ENV.lock()
        && let Some(ref mut loaded) = *guard
    {
        loaded.replaced = true;
    }
}

pub fn runtime_restart_required(active_runtime_path: Option<&Path>) -> bool {
    let Ok(guard) = ORT_ENV.lock() else {
        return false;
    };
    let Some(ref loaded) = *guard else {
        return false;
    };
    if loaded.replaced {
        return true;
    }
    let Some(path) = active_runtime_path else {
        return false;
    };
    decide_ort_env(
        Some((&loaded.runtime_path, loaded.replaced)),
        &normalize_runtime_path(path),
    ) != OrtEnvDecision::Reuse
}

pub fn default_thread_count(detected_cores: usize) -> usize {
    (detected_cores / 2).clamp(1, 4)
}

#[cfg(any(windows, test))]
fn count_matching_physical_cores<I>(core_groups: I, process_affinity: Option<(u16, usize)>) -> usize
where
    I: IntoIterator<Item = Vec<(u16, usize)>>,
{
    core_groups
        .into_iter()
        .filter(|groups| match process_affinity {
            Some((proc_group, proc_mask)) => groups
                .iter()
                .any(|&(group, mask)| group == proc_group && (mask & proc_mask) != 0),
            None => !groups.is_empty(),
        })
        .count()
}

#[cfg(windows)]
fn detect_os_physical_cores() -> Option<usize> {
    use std::mem::{offset_of, size_of};
    use windows::Win32::System::{
        SystemInformation::{
            GROUP_AFFINITY, GetLogicalProcessorInformationEx, PROCESSOR_RELATIONSHIP,
            RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
        },
        Threading::{GetCurrentProcess, GetProcessAffinityMask, GetProcessGroupAffinity},
    };

    let mut returned_len: u32 = 0;
    let _ =
        unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut returned_len) };
    let byte_len = returned_len as usize;
    if byte_len == 0 {
        return None;
    }

    let elem_size = size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
    let mut buffer =
        vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX::default(); byte_len.div_ceil(elem_size)];
    let mut actual_len = (buffer.len() * elem_size) as u32;
    unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            Some(buffer.as_mut_ptr()),
            &mut actual_len,
        )
    }
    .ok()?;
    let actual_bytes = (actual_len as usize).min(buffer.len() * elem_size);

    let rel_offset = offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Relationship);
    let size_offset = offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Size);
    let anon_offset = offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous);
    let group_count_offset = offset_of!(PROCESSOR_RELATIONSHIP, GroupCount);
    let group_mask_offset = offset_of!(PROCESSOR_RELATIONSHIP, GroupMask);
    let header_min = anon_offset + size_of::<PROCESSOR_RELATIONSHIP>();

    let raw = buffer.as_ptr().cast::<u8>();
    let mut cores: Vec<Vec<(u16, usize)>> = Vec::new();
    let mut offset = 0usize;
    while offset + size_offset + size_of::<u32>() <= actual_bytes {
        let entry_size =
            unsafe { raw.add(offset + size_offset).cast::<u32>().read_unaligned() } as usize;
        if entry_size == 0 || offset + entry_size > actual_bytes {
            break;
        }
        let relationship = unsafe {
            raw.add(offset + rel_offset)
                .cast::<windows::Win32::System::SystemInformation::LOGICAL_PROCESSOR_RELATIONSHIP>()
                .read_unaligned()
        };
        if relationship == RelationProcessorCore && entry_size >= header_min {
            let group_count = unsafe {
                raw.add(offset + anon_offset + group_count_offset)
                    .cast::<u16>()
                    .read_unaligned()
            } as usize;
            let masks_start = offset + anon_offset + group_mask_offset;
            let masks_bytes = group_count.saturating_mul(size_of::<GROUP_AFFINITY>());
            if masks_start.saturating_add(masks_bytes) <= offset + entry_size {
                let mut groups = Vec::with_capacity(group_count);
                for i in 0..group_count {
                    let ga = unsafe {
                        raw.add(masks_start + i * size_of::<GROUP_AFFINITY>())
                            .cast::<GROUP_AFFINITY>()
                            .read_unaligned()
                    };
                    if ga.Mask != 0 {
                        groups.push((ga.Group, ga.Mask));
                    }
                }
                cores.push(groups);
            }
        }
        offset += entry_size;
    }

    let process = unsafe { GetCurrentProcess() };
    let mut proc_group_count: u16 = 1;
    let mut proc_group: u16 = 0;
    let single_group =
        unsafe { GetProcessGroupAffinity(process, &mut proc_group_count, &mut proc_group) };
    let process_affinity = if single_group.as_bool() && proc_group_count == 1 {
        let mut process_mask: usize = 0;
        let mut system_mask: usize = 0;
        if unsafe { GetProcessAffinityMask(process, &mut process_mask, &mut system_mask) }.is_ok()
            && process_mask != 0
        {
            Some((proc_group, process_mask))
        } else {
            None
        }
    } else {
        None
    };

    let matched = count_matching_physical_cores(cores, process_affinity);
    (matched > 0).then_some(matched)
}

#[cfg(target_os = "macos")]
fn detect_os_physical_cores() -> Option<usize> {
    use std::ffi::{c_char, c_int, c_void};

    unsafe extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *mut c_void,
            newlen: usize,
        ) -> c_int;
    }

    let mut cores: i32 = 0;
    let mut size = std::mem::size_of::<i32>();
    let rc = unsafe {
        sysctlbyname(
            c"hw.physicalcpu".as_ptr(),
            (&mut cores as *mut i32).cast::<c_void>(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc == 0 && cores > 0 {
        Some(cores as usize)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn detect_os_physical_cores() -> Option<usize> {
    use std::collections::HashSet;

    let mut pairs = HashSet::new();
    let entries = std::fs::read_dir("/sys/devices/system/cpu").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(suffix) = name.strip_prefix("cpu") else {
            continue;
        };
        if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let topology = entry.path().join("topology");
        let Ok(pkg) = std::fs::read_to_string(topology.join("physical_package_id")) else {
            continue;
        };
        let Ok(core) = std::fs::read_to_string(topology.join("core_id")) else {
            continue;
        };
        if let (Ok(pkg_id), Ok(core_id)) = (pkg.trim().parse::<u32>(), core.trim().parse::<u32>()) {
            pairs.insert((pkg_id, core_id));
        }
    }
    (!pairs.is_empty()).then_some(pairs.len())
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn detect_os_physical_cores() -> Option<usize> {
    None
}

pub fn detect_physical_cores() -> usize {
    detect_os_physical_cores()
        .filter(|&cores| cores > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(usize::from)
                .unwrap_or(2)
        })
}

pub fn resolve_thread_count(configured: u32) -> usize {
    if configured == 0 {
        default_thread_count(detect_physical_cores())
    } else {
        (configured as usize).clamp(1, 64)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnnxSessionKey {
    pub runtime_path: PathBuf,
    pub pack_dir: PathBuf,
    pub threads: usize,
    pub execution_provider: OnnxExecutionProvider,
}

pub(crate) trait OnnxInferenceEngine: Send + Sync {
    fn detect(&mut self, input: &DetInput) -> Result<(Vec<f32>, usize, usize), OcrError>;
    fn classify(&mut self, crops: &[&RgbImage]) -> Result<Vec<bool>, OcrError>;
    fn recognize_batch(&mut self, crops: &[&RgbImage]) -> Result<Vec<(String, f32)>, OcrError>;
}

pub(crate) type OnnxSessionLoader =
    Arc<dyn Fn(&OnnxSessionKey) -> Result<Box<dyn OnnxInferenceEngine>, OcrError> + Send + Sync>;

fn ensure_ort_environment(runtime_path: &Path) -> Result<Environment, OcrError> {
    if !runtime_path.is_file() {
        return Err(OcrError::new(
            OcrErrorCode::ModelMissing,
            format!(
                "ONNX Runtime library not found at {}",
                runtime_path.display()
            ),
        ));
    }

    let normalized = normalize_runtime_path(runtime_path);
    let mut guard = ORT_ENV.lock().map_err(|_| {
        OcrError::new(
            OcrErrorCode::InvalidResponse,
            "ONNX Runtime environment registry is unavailable",
        )
    })?;
    if let Some(ref loaded) = *guard {
        match decide_ort_env(
            Some((loaded.runtime_path.as_path(), loaded.replaced)),
            &normalized,
        ) {
            OrtEnvDecision::Reuse => return Ok(loaded.env.clone()),
            OrtEnvDecision::RestartRequired { loaded_path } => {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!(
                        "ONNX Runtime was updated (loaded {}, requested {}); restart Lexique to use the new runtime version",
                        loaded_path.display(),
                        normalized.display()
                    ),
                ));
            }
            OrtEnvDecision::Init => {}
        }
    }

    let builder = ort::init_from(runtime_path).map_err(|err| {
        OcrError::new(
            OcrErrorCode::ModelMissing,
            format!(
                "Failed to load ONNX Runtime library from {}: {err}",
                runtime_path.display()
            ),
        )
    })?;
    let env = builder
        .with_name("lexique-ocr")
        .with_execution_providers([ep::CPU::default().with_arena_allocator(true).build()])
        .build()
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to initialize ONNX Runtime environment: {err}"),
            )
        })?;
    *guard = Some(LoadedOrtEnvironment {
        runtime_path: normalized,
        env: env.clone(),
        replaced: false,
    });
    Ok(env)
}

fn build_cpu_session(
    env: &Environment,
    model_path: &Path,
    threads: usize,
    execution_provider: OnnxExecutionProvider,
) -> Result<Session, OcrError> {
    if !model_path.is_file() {
        return Err(OcrError::new(
            OcrErrorCode::ModelMissing,
            format!("ONNX model file missing: {}", model_path.display()),
        ));
    }

    let cpu_ep = match execution_provider {
        OnnxExecutionProvider::Cpu => ep::CPU::default().with_arena_allocator(true).build(),
    };

    Session::builder(env)
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to create ONNX session builder: {err}"),
            )
        })?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to set ONNX optimization level: {err}"),
            )
        })?
        .with_intra_threads(threads)
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to configure ONNX intra threads: {err}"),
            )
        })?
        .with_inter_threads(1)
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to configure ONNX inter threads: {err}"),
            )
        })?
        .with_execution_providers([cpu_ep])
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to register ONNX CPU execution provider: {err}"),
            )
        })?
        .commit_from_file(model_path)
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to load ONNX model {}: {err}", model_path.display()),
            )
        })
}

fn inspect_input_hw(session: &Session, default_h: usize, default_w: usize) -> (usize, usize) {
    if let Some(input) = session.inputs().first()
        && let ValueType::Tensor { shape, .. } = input.dtype()
        && shape.len() == 4
    {
        let h = if shape[2] > 0 {
            shape[2] as usize
        } else {
            default_h
        };
        let w = if shape[3] > 0 {
            shape[3] as usize
        } else {
            default_w
        };
        return (h, w);
    }
    (default_h, default_w)
}

struct OrtPipelineSession {
    det: Session,
    cls: Option<(Session, usize, usize)>,
    rec: Session,
    rec_h: usize,
    charset: CtcCharset,
}

impl OrtPipelineSession {
    fn load(key: &OnnxSessionKey) -> Result<Self, OcrError> {
        let env = ensure_ort_environment(&key.runtime_path)?;
        let det_path = key.pack_dir.join("det.onnx");
        let rec_path = key.pack_dir.join("rec.onnx");
        let cls_path = key.pack_dir.join("cls.onnx");
        let keys_path = key.pack_dir.join("keys.txt");

        let keys_content = std::fs::read_to_string(&keys_path).map_err(|err| {
            OcrError::new(
                OcrErrorCode::ModelMissing,
                format!(
                    "Failed to read ONNX keys.txt at {}: {err}",
                    keys_path.display()
                ),
            )
        })?;

        let det = build_cpu_session(&env, &det_path, key.threads, key.execution_provider)?;
        let cls = if cls_path.is_file() {
            let session = build_cpu_session(&env, &cls_path, key.threads, key.execution_provider)?;
            let (cls_h, cls_w) = inspect_input_hw(&session, DEFAULT_CLS_H, DEFAULT_CLS_W);
            Some((session, cls_h, cls_w))
        } else {
            None
        };
        let rec = build_cpu_session(&env, &rec_path, key.threads, key.execution_provider)?;
        let (rec_h, _) = inspect_input_hw(&rec, DEFAULT_REC_H, MIN_REC_W);

        // Prefer ONNX model embedded `character` metadata when present (RapidOCR models embed
        // the exact CTC token ordering they were trained with, which can differ from external
        // PaddleOCR dict files); fall back to pack `keys.txt` when metadata is absent or empty.
        let charset = if let Ok(meta) = rec.metadata()
            && let Some(meta_chars) = meta.custom("character")
            && !meta_chars.trim().is_empty()
        {
            CtcCharset::from_metadata_str(&meta_chars)
        } else {
            CtcCharset::from_keys_str(&keys_content)
        };

        Ok(Self {
            det,
            cls,
            rec,
            rec_h,
            charset,
        })
    }
}

impl OnnxInferenceEngine for OrtPipelineSession {
    fn detect(&mut self, input: &DetInput) -> Result<(Vec<f32>, usize, usize), OcrError> {
        let tensor =
            Tensor::from_array(([1usize, 3, input.height, input.width], input.data.clone()))
                .map_err(|err| {
                    OcrError::new(
                        OcrErrorCode::InvalidResponse,
                        format!("Failed to build det input tensor: {err}"),
                    )
                })?;
        let outputs = self.det.run(ort::inputs![tensor]).map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("ONNX detection inference failed: {err}"),
            )
        })?;
        let (shape, data) = outputs[0].try_extract_tensor::<f32>().map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to extract det output tensor: {err}"),
            )
        })?;
        let (map_h, map_w) = match shape.len() {
            4 => (shape[2].max(0) as usize, shape[3].max(0) as usize),
            3 => (shape[1].max(0) as usize, shape[2].max(0) as usize),
            _ => {
                return Err(OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Unexpected det output shape: {shape:?}"),
                ));
            }
        };
        Ok((data.to_vec(), map_w, map_h))
    }

    fn classify(&mut self, crops: &[&RgbImage]) -> Result<Vec<bool>, OcrError> {
        let Some((ref mut cls_session, cls_h, cls_w)) = self.cls else {
            return Ok(vec![false; crops.len()]);
        };
        if crops.is_empty() {
            return Ok(Vec::new());
        }
        let batch_data = cls_preprocess(crops, cls_h, cls_w);
        let tensor =
            Tensor::from_array(([crops.len(), 3, cls_h, cls_w], batch_data)).map_err(|err| {
                OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Failed to build cls input tensor: {err}"),
                )
            })?;
        let outputs = cls_session.run(ort::inputs![tensor]).map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("ONNX cls inference failed: {err}"),
            )
        })?;
        let (shape, data) = outputs[0].try_extract_tensor::<f32>().map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to extract cls output tensor: {err}"),
            )
        })?;
        let cols = if shape.len() >= 2 {
            shape[1].max(0) as usize
        } else {
            2
        };
        if cols < 2 {
            return Ok(vec![false; crops.len()]);
        }
        let mut flags = Vec::with_capacity(crops.len());
        for i in 0..crops.len() {
            let start = i * cols;
            if start + cols <= data.len() {
                flags.push(cls_should_rotate_180(
                    &data[start..start + cols],
                    CLS_THRESH,
                ));
            } else {
                flags.push(false);
            }
        }
        Ok(flags)
    }

    fn recognize_batch(&mut self, crops: &[&RgbImage]) -> Result<Vec<(String, f32)>, OcrError> {
        if crops.is_empty() {
            return Ok(Vec::new());
        }
        let (batch_data, batch_w) = rec_preprocess_batch(crops, self.rec_h, MIN_REC_W, MAX_REC_W);
        let tensor = Tensor::from_array(([crops.len(), 3, self.rec_h, batch_w], batch_data))
            .map_err(|err| {
                OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("Failed to build rec input tensor: {err}"),
                )
            })?;
        let outputs = self.rec.run(ort::inputs![tensor]).map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("ONNX recognition inference failed: {err}"),
            )
        })?;
        let (shape, data) = outputs[0].try_extract_tensor::<f32>().map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Failed to extract rec output tensor: {err}"),
            )
        })?;
        if shape.len() != 3 {
            return Err(OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("Unexpected rec output shape: {shape:?}"),
            ));
        }
        let batch_n = shape[0].max(0) as usize;
        let seq_len = shape[1].max(0) as usize;
        let num_classes = shape[2].max(0) as usize;
        let stride = seq_len * num_classes;

        let mut results = Vec::with_capacity(crops.len());
        for i in 0..crops.len().min(batch_n) {
            let start = i * stride;
            if start + stride <= data.len() {
                results.push(ctc_greedy_decode(
                    &data[start..start + stride],
                    seq_len,
                    num_classes,
                    &self.charset,
                ));
            } else {
                results.push((String::new(), 0.0));
            }
        }
        Ok(results)
    }
}

struct LoadedSession {
    key: OnnxSessionKey,
    engine: Arc<Mutex<Box<dyn OnnxInferenceEngine>>>,
}

#[derive(Default)]
struct OnnxSessionState {
    loaded: Option<LoadedSession>,
    generation: u64,
    unload_timer: Option<AbortHandle>,
}

pub struct OnnxLocalRuntime {
    state: Arc<Mutex<OnnxSessionState>>,
    loader: OnnxSessionLoader,
}

impl Default for OnnxLocalRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl OnnxLocalRuntime {
    pub fn new() -> Self {
        Self::with_loader(Arc::new(|key| {
            OrtPipelineSession::load(key)
                .map(|session| Box::new(session) as Box<dyn OnnxInferenceEngine>)
        }))
    }

    pub(crate) fn with_loader(loader: OnnxSessionLoader) -> Self {
        Self {
            state: Arc::new(Mutex::new(OnnxSessionState::default())),
            loader,
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.state
            .lock()
            .ok()
            .is_some_and(|guard| guard.loaded.is_some())
    }

    pub fn release(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.generation = guard.generation.wrapping_add(1);
            if let Some(handle) = guard.unload_timer.take() {
                handle.abort();
            }
            guard.loaded.take();
        }
    }

    fn schedule_unload(&self, delay: Duration) {
        let generation = {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            if guard.loaded.is_none() {
                return;
            }
            if let Some(handle) = guard.unload_timer.take() {
                handle.abort();
            }
            guard.generation
        };

        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let deadline = tokio::time::Instant::now() + delay;
        let state = Arc::clone(&self.state);
        let handle = rt.spawn(async move {
            tokio::time::sleep_until(deadline).await;
            if let Ok(mut guard) = state.lock()
                && guard.generation == generation
            {
                guard.loaded.take();
                guard.unload_timer = None;
            }
        });
        if let Ok(mut guard) = self.state.lock() {
            if guard.generation == generation && guard.loaded.is_some() {
                guard.unload_timer = Some(handle.abort_handle());
            } else {
                handle.abort();
            }
        }
    }

    pub fn schedule_switch_unload(&self, delay: Duration) {
        self.schedule_unload(delay);
    }

    pub fn schedule_idle_unload(&self, delay: Duration) {
        self.schedule_unload(delay);
    }

    async fn acquire_engine(
        &self,
        key: OnnxSessionKey,
        cancel: &CancellationToken,
    ) -> Result<Arc<Mutex<Box<dyn OnnxInferenceEngine>>>, OcrError> {
        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }
        {
            let mut guard = self.state.lock().map_err(|_| {
                OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    "ONNX session cache is unavailable",
                )
            })?;
            guard.generation = guard.generation.wrapping_add(1);
            if let Some(handle) = guard.unload_timer.take() {
                handle.abort();
            }
            if let Some(ref existing) = guard.loaded {
                if existing.key == key {
                    return Ok(Arc::clone(&existing.engine));
                }
                // Drop old session before loading replacement to bound memory usage.
                guard.loaded.take();
            }
        }

        let loader = Arc::clone(&self.loader);
        let key_for_load = key.clone();
        let loaded_engine = tokio::task::spawn_blocking(move || loader(&key_for_load))
            .await
            .map_err(|err| {
                OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    format!("ONNX session load task failed: {err}"),
                )
            })??;

        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }

        let engine = Arc::new(Mutex::new(loaded_engine));
        if let Ok(mut guard) = self.state.lock() {
            guard.generation = guard.generation.wrapping_add(1);
            guard.loaded = Some(LoadedSession {
                key,
                engine: Arc::clone(&engine),
            });
        }
        Ok(engine)
    }

    pub async fn recognize_with_paths(
        &self,
        runtime_path: PathBuf,
        pack_dir: PathBuf,
        image: &RgbaImage,
        preferences: &OcrPreferences,
        cancel: CancellationToken,
    ) -> Result<OcrProviderOutput, OcrError> {
        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }
        let key = OnnxSessionKey {
            runtime_path,
            pack_dir,
            threads: resolve_thread_count(preferences.onnx_local.threads),
            execution_provider: preferences.onnx_local.execution_provider,
        };
        let engine = self.acquire_engine(key, &cancel).await?;

        let img_owned = image.clone();
        let cancel_for_infer = cancel.clone();
        let params = DbNetParams::default();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = engine.lock().map_err(|_| {
                OcrError::new(
                    OcrErrorCode::InvalidResponse,
                    "ONNX inference session lock poisoned",
                )
            })?;
            run_inference_pipeline(guard.as_mut(), &img_owned, &params, &cancel_for_infer)
        })
        .await
        .map_err(|err| {
            OcrError::new(
                OcrErrorCode::InvalidResponse,
                format!("ONNX inference task failed: {err}"),
            )
        })?;

        let idle_minutes = if preferences.onnx_local.idle_timeout_minutes == 0 {
            DEFAULT_IDLE_TIMEOUT_MINUTES
        } else {
            preferences.onnx_local.idle_timeout_minutes.clamp(1, 120)
        };
        self.schedule_idle_unload(Duration::from_secs(u64::from(idle_minutes) * 60));

        result
    }
}

pub struct OnnxLocalProvider {
    database: PathBuf,
    runtime: Arc<OnnxLocalRuntime>,
}

impl OnnxLocalProvider {
    pub fn new(database: PathBuf, runtime: Arc<OnnxLocalRuntime>) -> Self {
        Self { database, runtime }
    }
}

impl OcrProvider for OnnxLocalProvider {
    fn engine_id(&self) -> OcrEngineId {
        OcrEngineId::OnnxLocal
    }

    fn recognize<'a>(
        &'a self,
        image: &'a RgbaImage,
        preferences: &'a OcrPreferences,
        cancel: CancellationToken,
    ) -> OcrProviderFuture<'a> {
        let database = self.database.clone();
        let runtime = Arc::clone(&self.runtime);
        Box::pin(async move {
            if cancel.is_cancelled() {
                return Err(OcrError::cancelled());
            }
            let runtime_path = model_manager::resolve_active_runtime(&database, preferences)?;
            let pack_dir = model_manager::resolve_active_pack(&database, preferences)?;
            runtime
                .recognize_with_paths(runtime_path, pack_dir, image, preferences, cancel)
                .await
        })
    }
}

pub(crate) fn run_inference_pipeline(
    engine: &mut dyn OnnxInferenceEngine,
    image: &RgbaImage,
    params: &DbNetParams,
    cancel: &CancellationToken,
) -> Result<OcrProviderOutput, OcrError> {
    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }
    if image.width() == 0 || image.height() == 0 {
        return Err(OcrError::new(
            OcrErrorCode::InvalidResponse,
            "Cannot run ONNX OCR on an empty image",
        ));
    }

    let rgb = rgba_to_rgb_white_bg(image);
    let det_input = det_preprocess(&rgb, params);
    let (prob_map, map_w, map_h) = engine.detect(&det_input)?;

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    let boxes = dbnet_extract_boxes(&prob_map, map_w, map_h, &det_input, params);
    if boxes.is_empty() {
        return Ok(OcrProviderOutput {
            text: String::new(),
            confidence: None,
            truncated: false,
        });
    }

    let mut cropped: Vec<(usize, RgbImage)> = Vec::with_capacity(boxes.len());
    for (idx, detected) in boxes.iter().enumerate() {
        if let Some(crop) = perspective_crop(&rgb, &detected.quad) {
            cropped.push((idx, crop));
        }
    }
    if cropped.is_empty() {
        return Ok(OcrProviderOutput {
            text: String::new(),
            confidence: None,
            truncated: false,
        });
    }

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    // Optional direction classification (`cls`) in small batches with cancellation checks.
    for chunk in cropped.chunks_mut(CLS_BATCH_SIZE) {
        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }
        let refs: Vec<&RgbImage> = chunk.iter().map(|(_, img)| img).collect();
        let rotate_flags = engine.classify(&refs)?;
        for ((_, img), should_flip) in chunk.iter_mut().zip(rotate_flags.into_iter()) {
            if should_flip {
                *img = image::imageops::rotate180(img);
            }
        }
    }

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    // Sort crop indices by width/height aspect ratio so each rec batch has minimal right padding.
    let mut order: Vec<usize> = (0..cropped.len()).collect();
    order.sort_by(|&a, &b| {
        let (aw, ah) = cropped[a].1.dimensions();
        let (bw, bh) = cropped[b].1.dimensions();
        let ra = aw as f32 / ah.max(1) as f32;
        let rb = bw as f32 / bh.max(1) as f32;
        ra.total_cmp(&rb)
    });

    let mut recognized = Vec::with_capacity(cropped.len());
    for batch_indices in order.chunks(REC_BATCH_SIZE) {
        if cancel.is_cancelled() {
            return Err(OcrError::cancelled());
        }
        let refs: Vec<&RgbImage> = batch_indices.iter().map(|&i| &cropped[i].1).collect();
        let decoded = engine.recognize_batch(&refs)?;
        for (&crop_idx, (text, score)) in batch_indices.iter().zip(decoded.into_iter()) {
            let orig_box_idx = cropped[crop_idx].0;
            recognized.push(RecognizedBox {
                quad: boxes[orig_box_idx].quad,
                text,
                score,
            });
        }
    }

    if cancel.is_cancelled() {
        return Err(OcrError::cancelled());
    }

    let (text, confidence) = sort_and_join_boxes(&recognized, MIN_TEXT_SCORE);
    Ok(OcrProviderOutput {
        text,
        confidence,
        truncated: false,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use image::Rgba;
    use lexique_storage::{OnnxLanguagePack, OnnxModelTier};

    use super::*;
    use crate::ocr::manager::OcrManager;

    struct CountingEngine {
        drops: Arc<AtomicUsize>,
        rec_calls: Arc<AtomicUsize>,
        cancel_after_det: Option<CancellationToken>,
        flip_first: bool,
        saw_rotated_first: Arc<Mutex<Option<bool>>>,
        texts: Vec<(String, f32)>,
    }

    impl Drop for CountingEngine {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl OnnxInferenceEngine for CountingEngine {
        fn detect(&mut self, input: &DetInput) -> Result<(Vec<f32>, usize, usize), OcrError> {
            let mut map = vec![0.0_f32; input.width * input.height];
            let y1_end = (input.height / 2).clamp(20, 40);
            for y in 8..y1_end {
                for x in 8..(input.width - 8).max(16) {
                    map[y * input.width + x] = 0.95;
                }
            }
            if let Some(ref token) = self.cancel_after_det {
                token.cancel();
            }
            Ok((map, input.width, input.height))
        }

        fn classify(&mut self, crops: &[&RgbImage]) -> Result<Vec<bool>, OcrError> {
            let mut flags = vec![false; crops.len()];
            if self.flip_first && !flags.is_empty() {
                flags[0] = true;
            }
            Ok(flags)
        }

        fn recognize_batch(&mut self, crops: &[&RgbImage]) -> Result<Vec<(String, f32)>, OcrError> {
            self.rec_calls.fetch_add(1, Ordering::SeqCst);
            if let Some(first) = crops.first() {
                let (w, h) = first.dimensions();
                let br = first.get_pixel(w.saturating_sub(1), h.saturating_sub(1)).0;
                let tl = first.get_pixel(0, 0).0;
                let br_is_red = br[0] > 150 && br[1] < 50 && br[2] < 50;
                let tl_is_white = tl[0] > 200 && tl[1] > 200 && tl[2] > 200;
                *self.saw_rotated_first.lock().unwrap() = Some(br_is_red && tl_is_white);
            }
            Ok(crops
                .iter()
                .enumerate()
                .map(|(i, _)| {
                    self.texts
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| ("Où est le café ?".into(), 0.96))
                })
                .collect())
        }
    }

    #[test]
    fn default_thread_count_uses_half_cores_capped_at_four_and_respects_override() {
        assert_eq!(default_thread_count(1), 1);
        assert_eq!(default_thread_count(2), 1);
        assert_eq!(default_thread_count(4), 2);
        assert_eq!(default_thread_count(6), 3);
        assert_eq!(default_thread_count(8), 4);
        assert_eq!(default_thread_count(16), 4);
        assert_eq!(default_thread_count(32), 4);

        assert_eq!(resolve_thread_count(3), 3);
        assert_eq!(resolve_thread_count(8), 8);
        assert_eq!(resolve_thread_count(128), 64);

        let physical = detect_physical_cores();
        let logical = std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1);
        assert!(physical >= 1 && physical <= logical);
        assert_eq!(resolve_thread_count(0), default_thread_count(physical));
    }

    #[test]
    fn physical_core_topology_counting_uses_physical_cores_not_logical_threads() {
        // 4 physical cores / 8 logical SMT threads -> 4 physical cores -> default 2 threads (not 4).
        let four_core_eight_thread = vec![
            vec![(0, 0x03)],
            vec![(0, 0x0c)],
            vec![(0, 0x30)],
            vec![(0, 0xc0)],
        ];
        let detected_4c8t =
            count_matching_physical_cores(four_core_eight_thread, Some((0, 0x00ff)));
        assert_eq!(detected_4c8t, 4);
        assert_eq!(default_thread_count(detected_4c8t), 2);

        // 8 physical cores / 16 logical threads restricted to 4 physical cores (0x00ff) -> 4 -> 2 threads.
        let eight_core_sixteen_thread = vec![
            vec![(0, 0x0003)],
            vec![(0, 0x000c)],
            vec![(0, 0x0030)],
            vec![(0, 0x00c0)],
            vec![(0, 0x0300)],
            vec![(0, 0x0c00)],
            vec![(0, 0x3000)],
            vec![(0, 0xc000)],
        ];
        assert_eq!(
            count_matching_physical_cores(eight_core_sixteen_thread.clone(), Some((0, 0x00ff))),
            4
        );
        assert_eq!(
            count_matching_physical_cores(eight_core_sixteen_thread.clone(), Some((0, 0xffff))),
            8
        );
        assert_eq!(
            count_matching_physical_cores(eight_core_sixteen_thread, Some((0, 0x0001))),
            1
        );

        // Multi-group process affinity fallback counts all non-empty physical core records once each.
        let multi_group = vec![
            vec![(0, 0x03), (1, 0x03)],
            vec![(0, 0x0c)],
            vec![(1, 0x0c)],
            vec![],
        ];
        assert_eq!(count_matching_physical_cores(multi_group, None), 3);
    }

    #[tokio::test]
    async fn missing_runtime_or_pack_returns_model_missing_error() {
        let dir = std::env::temp_dir().join(format!(
            "lexique-onnx-missing-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("lexique.sqlite3");
        let runtime = Arc::new(OnnxLocalRuntime::new());
        let provider = OnnxLocalProvider::new(db, runtime);
        let prefs = OcrPreferences::default();
        let img = RgbaImage::from_pixel(64, 32, Rgba([255, 255, 255, 255]));

        let err = provider
            .recognize(&img, &prefs, CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(err.code, OcrErrorCode::ModelMissing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn lazy_load_reuses_warm_session_reloads_on_pack_switch_and_unloads_via_manager_hook() {
        let loads = Arc::new(AtomicUsize::new(0));
        let drops = Arc::new(AtomicUsize::new(0));
        let loads_c = Arc::clone(&loads);
        let drops_c = Arc::clone(&drops);

        let runtime = Arc::new(OnnxLocalRuntime::with_loader(Arc::new(move |_key| {
            loads_c.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(CountingEngine {
                drops: Arc::clone(&drops_c),
                rec_calls: Arc::new(AtomicUsize::new(0)),
                cancel_after_det: None,
                flip_first: false,
                saw_rotated_first: Arc::new(Mutex::new(None)),
                texts: vec![("Bonjour l’été".into(), 0.94)],
            }))
        })));

        let manager = OcrManager::default();
        let hook_rt = Arc::clone(&runtime);
        manager.set_onnx_release_hook(move || hook_rt.release());

        assert!(!runtime.is_loaded());
        let img = RgbaImage::from_pixel(64, 48, Rgba([255, 255, 255, 255]));
        let mut prefs = OcrPreferences::default();
        prefs.onnx_local.threads = 2;

        // First call -> lazy load
        let out1 = runtime
            .recognize_with_paths(
                PathBuf::from("rt/1.23.2/onnxruntime.dll"),
                PathBuf::from("packs/rapidocr-latin-mobile/1.0.0"),
                &img,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(out1.text, "Bonjour l’été");
        assert!(runtime.is_loaded());
        assert_eq!(loads.load(Ordering::SeqCst), 1);

        // Second call with identical key -> warm reuse
        let _ = runtime
            .recognize_with_paths(
                PathBuf::from("rt/1.23.2/onnxruntime.dll"),
                PathBuf::from("packs/rapidocr-latin-mobile/1.0.0"),
                &img,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        assert_eq!(drops.load(Ordering::SeqCst), 0);

        // Pack switch -> drops previous session and loads new one
        prefs.onnx_local.language_pack = OnnxLanguagePack::Ch;
        prefs.onnx_local.tier = OnnxModelTier::Server;
        let _ = runtime
            .recognize_with_paths(
                PathBuf::from("rt/1.23.2/onnxruntime.dll"),
                PathBuf::from("packs/paddleocr-ch-server/1.0.0"),
                &img,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(loads.load(Ordering::SeqCst), 2);
        assert_eq!(drops.load(Ordering::SeqCst), 1);

        // OcrManager release hook unloads session immediately
        manager.release_onnx_session();
        assert!(!runtime.is_loaded());
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn switch_unload_waits_30s_and_cancels_if_reused_before_deadline() {
        let drops = Arc::new(AtomicUsize::new(0));
        let drops_c = Arc::clone(&drops);
        let runtime = Arc::new(OnnxLocalRuntime::with_loader(Arc::new(move |_key| {
            Ok(Box::new(CountingEngine {
                drops: Arc::clone(&drops_c),
                rec_calls: Arc::new(AtomicUsize::new(0)),
                cancel_after_det: None,
                flip_first: false,
                saw_rotated_first: Arc::new(Mutex::new(None)),
                texts: vec![("Café".into(), 0.95)],
            }))
        })));

        let img = RgbaImage::from_pixel(64, 48, Rgba([255, 255, 255, 255]));
        let prefs = OcrPreferences::default();
        runtime
            .recognize_with_paths(
                PathBuf::from("rt"),
                PathBuf::from("pack"),
                &img,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert!(runtime.is_loaded());

        // Schedule 30s delayed switch unload
        runtime.schedule_switch_unload(SWITCH_UNLOAD_DELAY);
        tokio::time::advance(Duration::from_secs(20)).await;
        tokio::task::yield_now().await;
        assert!(runtime.is_loaded());

        // Reusing before 30s cancels the switch unload
        runtime
            .recognize_with_paths(
                PathBuf::from("rt"),
                PathBuf::from("pack"),
                &img,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        tokio::time::advance(Duration::from_secs(20)).await;
        tokio::task::yield_now().await;
        assert!(runtime.is_loaded());

        // Now let a fresh 30s switch unload elapse
        runtime.schedule_switch_unload(SWITCH_UNLOAD_DELAY);
        tokio::time::advance(Duration::from_secs(31)).await;
        tokio::task::yield_now().await;
        assert!(!runtime.is_loaded());
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn idle_unload_releases_session_after_configured_timeout() {
        let drops = Arc::new(AtomicUsize::new(0));
        let drops_c = Arc::clone(&drops);
        let runtime = Arc::new(OnnxLocalRuntime::with_loader(Arc::new(move |_key| {
            Ok(Box::new(CountingEngine {
                drops: Arc::clone(&drops_c),
                rec_calls: Arc::new(AtomicUsize::new(0)),
                cancel_after_det: None,
                flip_first: false,
                saw_rotated_first: Arc::new(Mutex::new(None)),
                texts: vec![("Été".into(), 0.95)],
            }))
        })));

        let img = RgbaImage::from_pixel(64, 48, Rgba([255, 255, 255, 255]));
        let mut prefs = OcrPreferences::default();
        prefs.onnx_local.idle_timeout_minutes = 10;
        runtime
            .recognize_with_paths(
                PathBuf::from("rt"),
                PathBuf::from("pack"),
                &img,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert!(runtime.is_loaded());

        tokio::time::advance(Duration::from_secs(590)).await;
        tokio::task::yield_now().await;
        assert!(runtime.is_loaded());

        tokio::time::advance(Duration::from_secs(15)).await;
        tokio::task::yield_now().await;
        assert!(!runtime.is_loaded());
        assert_eq!(drops.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn cooperative_cancellation_stops_between_detection_and_recognition() {
        let token = CancellationToken::new();
        let rec_calls = Arc::new(AtomicUsize::new(0));
        let mut engine = CountingEngine {
            drops: Arc::new(AtomicUsize::new(0)),
            rec_calls: Arc::clone(&rec_calls),
            cancel_after_det: Some(token.clone()),
            flip_first: false,
            saw_rotated_first: Arc::new(Mutex::new(None)),
            texts: vec![("Should not run".into(), 0.9)],
        };
        let img = RgbaImage::from_pixel(64, 48, Rgba([255, 255, 255, 255]));
        let err =
            run_inference_pipeline(&mut engine, &img, &DbNetParams::default(), &token).unwrap_err();
        assert_eq!(err.code, OcrErrorCode::Cancelled);
        assert_eq!(rec_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn pipeline_rotates_180_when_cls_flags_upside_down_and_preserves_french_accents() {
        let mut img = RgbaImage::from_pixel(64, 48, Rgba([255, 255, 255, 255]));
        for y in 0..20 {
            for x in 0..20 {
                img.put_pixel(x, y, Rgba([220, 10, 10, 255]));
            }
        }
        let saw_rotated = Arc::new(Mutex::new(None));
        let mut engine = CountingEngine {
            drops: Arc::new(AtomicUsize::new(0)),
            rec_calls: Arc::new(AtomicUsize::new(0)),
            cancel_after_det: None,
            flip_first: true,
            saw_rotated_first: Arc::clone(&saw_rotated),
            texts: vec![("Où est l’œuvre ?".into(), 0.96)],
        };
        let params = DbNetParams {
            border_pad: 0,
            ..DbNetParams::default()
        };
        let out =
            run_inference_pipeline(&mut engine, &img, &params, &CancellationToken::new()).unwrap();
        assert_eq!(out.text, "Où est l’œuvre ?");
        assert!(out.confidence.unwrap() > 95.0);
        assert_eq!(*saw_rotated.lock().unwrap(), Some(true));
    }

    #[test]
    fn ort_env_decision_requires_restart_on_runtime_path_change_or_replacement() {
        let v1 = Path::new("resources/ocr/runtime/1.23.2/onnxruntime.dll");
        let v2 = Path::new("resources/ocr/runtime/1.24.0/onnxruntime.dll");

        assert_eq!(decide_ort_env(None, v1), OrtEnvDecision::Init);
        assert_eq!(decide_ort_env(Some((v1, false)), v1), OrtEnvDecision::Reuse);
        assert_eq!(
            decide_ort_env(Some((v1, false)), v2),
            OrtEnvDecision::RestartRequired {
                loaded_path: v1.to_path_buf(),
            }
        );
        assert_eq!(
            decide_ort_env(Some((v1, true)), v1),
            OrtEnvDecision::RestartRequired {
                loaded_path: v1.to_path_buf(),
            }
        );
    }

    /// Optional offline benchmark invoked by `scripts/bench_onnx_ocr.py` with real ONNX runtime & packs.
    #[tokio::test]
    #[ignore = "Requires locally installed ONNX Runtime library and model pack via LEXIQUE_BENCH_* env vars"]
    async fn offline_model_benchmark() {
        let runtime_path = PathBuf::from(
            std::env::var("LEXIQUE_BENCH_RUNTIME").expect("LEXIQUE_BENCH_RUNTIME required"),
        );
        let pack_dir = PathBuf::from(
            std::env::var("LEXIQUE_BENCH_PACK").expect("LEXIQUE_BENCH_PACK required"),
        );
        let image_path = PathBuf::from(
            std::env::var("LEXIQUE_BENCH_IMAGE").expect("LEXIQUE_BENCH_IMAGE required"),
        );
        let threads: u32 = std::env::var("LEXIQUE_BENCH_THREADS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let warm_runs: usize = std::env::var("LEXIQUE_BENCH_RUNS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3)
            .max(1);

        let image = image::open(&image_path)
            .expect("Failed to open benchmark image")
            .to_rgba8();
        let mut prefs = OcrPreferences::default();
        prefs.onnx_local.threads = threads;

        let rt = OnnxLocalRuntime::new();
        let cold_start = std::time::Instant::now();
        let cold_out = rt
            .recognize_with_paths(
                runtime_path.clone(),
                pack_dir.clone(),
                &image,
                &prefs,
                CancellationToken::new(),
            )
            .await
            .expect("Cold ONNX recognition failed");
        let cold_ms = cold_start.elapsed().as_millis() as u64;

        let mut warm_ms = Vec::with_capacity(warm_runs);
        for _ in 0..warm_runs {
            let start = std::time::Instant::now();
            let _ = rt
                .recognize_with_paths(
                    runtime_path.clone(),
                    pack_dir.clone(),
                    &image,
                    &prefs,
                    CancellationToken::new(),
                )
                .await
                .expect("Warm ONNX recognition failed");
            warm_ms.push(start.elapsed().as_millis() as u64);
        }
        rt.release();

        let report = serde_json::json!({
            "runtime_path": runtime_path,
            "pack_dir": pack_dir,
            "image_path": image_path,
            "threads": resolve_thread_count(threads),
            "cold_ms": cold_ms,
            "warm_ms": warm_ms,
            "text": cold_out.text,
            "confidence": cold_out.confidence,
        });
        println!("LEXIQUE_ONNX_BENCH_JSON={report}");
    }
}
