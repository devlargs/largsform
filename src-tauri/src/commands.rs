//! Tauri commands (contracts/ipc.md). Thin adapters over `largsform-core`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use largsform_core::converter::{
    ConversionOptions, NoticeKind, OptionKind, PdfDpi, PdfLayout, SvgScale,
};
use largsform_core::error::{display_name, ConversionError, ErrorKind};
use largsform_core::format::{inspect, Format};
use largsform_core::job::{JobControl, JobEvent, JobId, JobItem, JobSpec};
use largsform_core::output::SourceId;
use largsform_core::registry::SourceTraits;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::state::{lock, AppState, SourceFile};

/// Error returned by commands (rejected promise on the TS side).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: String,
    pub message: String,
}

impl CommandError {
    fn new(kind: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.to_owned(),
            message: message.into(),
        }
    }
}

impl From<ConversionError> for CommandError {
    fn from(e: ConversionError) -> Self {
        let kind = serde_json::to_value(e.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "internal".to_owned());
        Self {
            kind,
            message: e.message,
        }
    }
}

type CmdResult<T> = Result<T, CommandError>;

// ---------------------------------------------------------------------------------------------
// add_files / remove_files
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rejected {
    pub path: PathBuf,
    pub error: ConversionError,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddFilesResult {
    pub added: Vec<SourceFile>,
    pub duplicates: Vec<PathBuf>,
    pub rejected: Vec<Rejected>,
}

/// Expands directories one level and drops anything that isn't a file.
fn expand_paths(paths: Vec<String>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        let p = PathBuf::from(p);
        if p.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&p) {
                let mut files: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|f| f.is_file() && !is_hidden(f))
                    .collect();
                files.sort();
                out.extend(files);
            }
        } else {
            out.push(p);
        }
    }
    out
}

fn is_hidden(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

#[tauri::command]
pub async fn add_files(
    paths: Vec<String>,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<AddFilesResult> {
    let state = state.inner().clone();
    let expanded = expand_paths(paths);
    let inspected = tauri::async_runtime::spawn_blocking(move || {
        expanded
            .into_iter()
            .map(|p| {
                let canonical = std::fs::canonicalize(&p).unwrap_or(p.clone());
                let info = inspect(&canonical);
                (p, canonical, info)
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| CommandError::new("internal", e.to_string()))?;

    let mut result = AddFilesResult {
        added: Vec::new(),
        duplicates: Vec::new(),
        rejected: Vec::new(),
    };
    let mut sources = lock(&state.sources);
    for (original, canonical, info) in inspected {
        if sources.values().any(|s| s.path == canonical) {
            result.duplicates.push(original);
            continue;
        }
        match info {
            Ok(info) if state.registry.can_read(info.format) => {
                // Thumbnails: the webview may read exactly the files the user added (C3).
                let _ = app.asset_protocol_scope().allow_file(&canonical);
                let file = SourceFile {
                    id: state.next_source_id(),
                    name: display_name(&canonical),
                    path: canonical,
                    info,
                };
                sources.insert(file.id, file.clone());
                result.added.push(file);
            }
            Ok(_) => result.rejected.push(Rejected {
                error: ConversionError::for_path(ErrorKind::Unsupported, &original)
                    .with_detail("this format is not available on this platform"),
                path: original,
            }),
            Err(error) => result.rejected.push(Rejected {
                path: original,
                error,
            }),
        }
    }
    Ok(result)
}

#[tauri::command]
pub fn remove_files(ids: Vec<SourceId>, state: State<'_, Arc<AppState>>) {
    let mut sources = lock(&state.sources);
    for id in ids {
        sources.remove(&id);
    }
}

// ---------------------------------------------------------------------------------------------
// get_targets
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeGroup {
    pub kind: NoticeKind,
    pub source_ids: Vec<SourceId>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    pub format: Format,
    pub applicable_to: Vec<SourceId>,
    pub skipped: Vec<SourceId>,
    pub options: Vec<OptionKind>,
    pub notices: Vec<NoticeGroup>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetsResult {
    pub targets: Vec<TargetInfo>,
}

#[tauri::command]
pub fn get_targets(ids: Vec<SourceId>, state: State<'_, Arc<AppState>>) -> TargetsResult {
    let sources = lock(&state.sources);
    let selected: Vec<&SourceFile> = ids.iter().filter_map(|id| sources.get(id)).collect();
    let registry = &state.registry;

    let mut by_output: BTreeMap<Format, TargetInfo> = BTreeMap::new();
    for src in &selected {
        let traits = SourceTraits {
            has_alpha: src.info.has_alpha.unwrap_or(false),
            multi_frame: src.info.frame_count.is_some_and(|n| n > 1),
            photographic: false,
        };
        for cap in registry.targets_for(src.info.format) {
            let t = by_output
                .entry(cap.output)
                .or_insert_with(|| empty_target(cap.output));
            t.applicable_to.push(src.id);
            for o in cap.options {
                if !t.options.contains(&o) {
                    t.options.push(o);
                }
            }
            for kind in registry.notices_for(src.info.format, cap.output, traits) {
                match t.notices.iter_mut().find(|g| g.kind == kind) {
                    Some(g) => g.source_ids.push(src.id),
                    None => t.notices.push(NoticeGroup {
                        kind,
                        source_ids: vec![src.id],
                    }),
                }
            }
        }
        // A file already in an output format is skipped for that target.
        if src.info.format.is_output() && registry.encoder(src.info.format).is_some() {
            by_output
                .entry(src.info.format)
                .or_insert_with(|| empty_target(src.info.format))
                .skipped
                .push(src.id);
        }
    }
    let mut targets: Vec<TargetInfo> = by_output.into_values().collect();
    for t in &mut targets {
        t.options.sort();
    }
    TargetsResult { targets }
}

fn empty_target(format: Format) -> TargetInfo {
    TargetInfo {
        format,
        applicable_to: Vec::new(),
        skipped: Vec::new(),
        options: Vec::new(),
        notices: Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// start_job / cancel
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionsDto {
    pub quality: Option<u8>,
    pub pdf_dpi: Option<u32>,
    pub svg_scale: Option<u32>,
    pub pdf_layout: Option<String>,
    pub output_dir: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartJobRequest {
    pub source_ids: Vec<SourceId>,
    pub target: Format,
    #[serde(default)]
    pub options: OptionsDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartJobResult {
    pub job_id: JobId,
}

pub fn parse_options(dto: &OptionsDto) -> CmdResult<ConversionOptions> {
    let invalid = |m: &str| CommandError::new("invalidOptions", m);
    let defaults = ConversionOptions::default();
    let opts = ConversionOptions {
        quality: dto.quality.unwrap_or(defaults.quality),
        pdf_dpi: match dto.pdf_dpi {
            None => defaults.pdf_dpi,
            Some(v) => PdfDpi::from_value(v)
                .ok_or_else(|| invalid("PDF resolution must be 72, 150 or 300 DPI."))?,
        },
        svg_scale: match dto.svg_scale {
            None => defaults.svg_scale,
            Some(v) => {
                SvgScale::from_value(v).ok_or_else(|| invalid("SVG scale must be 1×, 2× or 4×."))?
            }
        },
        pdf_layout: match dto.pdf_layout.as_deref() {
            None | Some("combine") => PdfLayout::Combine,
            Some("separate") => PdfLayout::Separate,
            Some(_) => return Err(invalid("PDF layout must be \"combine\" or \"separate\".")),
        },
        output_dir: dto
            .output_dir
            .as_ref()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    };
    opts.validate()
        .map_err(|m| CommandError::new("invalidOptions", m))?;
    Ok(opts)
}

/// Fails fast when a chosen output folder can't be written to.
fn check_output_dir(dir: &Path) -> CmdResult<()> {
    let probe = tempfile::Builder::new()
        .prefix(largsform_core::output::STAGING_PREFIX)
        .tempfile_in(dir);
    match probe {
        Ok(_) => Ok(()),
        Err(e) => Err(ConversionError::from_write_io(&e, dir).into()),
    }
}

#[tauri::command]
pub fn start_job(
    request: StartJobRequest,
    on_event: Channel<JobEvent>,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<StartJobResult> {
    let options = parse_options(&request.options)?;
    if let Some(dir) = &options.output_dir {
        check_output_dir(dir)?;
    }
    let items: Vec<JobItem> = {
        let sources = lock(&state.sources);
        request
            .source_ids
            .iter()
            .filter_map(|id| sources.get(id))
            .map(|s| JobItem {
                source_id: s.id,
                path: s.path.clone(),
                format: s.info.format,
            })
            .collect()
    };
    if items.is_empty() {
        return Err(CommandError::new(
            "nothingToConvert",
            "Add at least one file to convert.",
        ));
    }

    let job_id = state.next_job_id();
    let spec = JobSpec {
        id: job_id,
        items,
        target: request.target,
        options,
    };
    let control = JobControl::new(&spec);
    lock(&state.jobs).insert(job_id, control.clone());

    let state = state.inner().clone();
    state.running_jobs.fetch_add(1, Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let runner = state.runner();
        let st = state.clone();
        runner.run(&spec, &control, move |event| {
            if let JobEvent::ItemFinished { outputs, .. } = &event {
                let mut allowed = lock(&st.outputs);
                allowed.extend(outputs.iter().map(|o| o.path.clone()));
            }
            if let JobEvent::JobFinished {
                combined_output: Some(o),
                ..
            } = &event
            {
                lock(&st.outputs).insert(o.path.clone());
            }
            let _ = on_event.send(event);
        });
        lock(&state.jobs).remove(&job_id);
        state.running_jobs.fetch_sub(1, Ordering::SeqCst);
    });
    Ok(StartJobResult { job_id })
}

#[tauri::command]
pub fn cancel_job(job_id: JobId, state: State<'_, Arc<AppState>>) {
    if let Some(c) = lock(&state.jobs).get(&job_id) {
        c.cancel_job();
    }
}

#[tauri::command]
pub fn cancel_item(job_id: JobId, source_id: SourceId, state: State<'_, Arc<AppState>>) {
    if let Some(c) = lock(&state.jobs).get(&job_id) {
        c.cancel_item(source_id);
    }
}

// ---------------------------------------------------------------------------------------------
// open / reveal
// ---------------------------------------------------------------------------------------------

fn allowed_output(path: &str, state: &AppState) -> CmdResult<PathBuf> {
    let p = PathBuf::from(path);
    if lock(&state.outputs).contains(&p) {
        Ok(p)
    } else {
        Err(CommandError::new(
            "notAllowed",
            "Only files converted in this session can be opened.",
        ))
    }
}

#[tauri::command]
pub fn open_output(path: String, app: AppHandle, state: State<'_, Arc<AppState>>) -> CmdResult<()> {
    let p = allowed_output(&path, &state)?;
    app.opener()
        .open_path(p.to_string_lossy(), None::<&str>)
        .map_err(|e| CommandError::new("internal", e.to_string()))
}

#[tauri::command]
pub fn reveal_output(
    path: String,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> CmdResult<()> {
    let p = allowed_output(&path, &state)?;
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| CommandError::new("internal", e.to_string()))
}

/// Used by the exit handler: wait briefly for in-flight work so staging files can be removed.
pub fn wait_for_jobs(state: &AppState, timeout: std::time::Duration) {
    let start = std::time::Instant::now();
    while state.running_jobs.load(Ordering::SeqCst) > 0 && start.elapsed() < timeout {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_parsing() {
        let o = parse_options(&OptionsDto::default()).expect("defaults");
        assert_eq!(o, ConversionOptions::default());
        let o = parse_options(&OptionsDto {
            quality: Some(50),
            pdf_dpi: Some(300),
            svg_scale: Some(4),
            pdf_layout: Some("separate".into()),
            output_dir: Some(String::new()),
        })
        .expect("valid");
        assert_eq!(o.quality, 50);
        assert_eq!(o.pdf_dpi, PdfDpi::Dpi300);
        assert_eq!(o.svg_scale, SvgScale::X4);
        assert_eq!(o.pdf_layout, PdfLayout::Separate);
        assert_eq!(o.output_dir, None);
        for bad in [
            OptionsDto {
                quality: Some(0),
                ..Default::default()
            },
            OptionsDto {
                pdf_dpi: Some(96),
                ..Default::default()
            },
            OptionsDto {
                svg_scale: Some(3),
                ..Default::default()
            },
            OptionsDto {
                pdf_layout: Some("zip".into()),
                ..Default::default()
            },
        ] {
            assert_eq!(
                parse_options(&bad).expect_err("invalid").kind,
                "invalidOptions"
            );
        }
    }
}
