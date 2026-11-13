use crate::{
    background::inspect_background_image,
    packages,
    protocol::{DifficultyRequest, PROTOCOL_VERSION, StartJobInput},
    video::{inspect_video, validate_video_start_time},
};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_DESCRIPTOR_COUNT: usize = 16;
const MAX_DESCRIPTOR_LENGTH: usize = 64;
const MAX_SEED: u32 = 65_535;
const MAX_DIFFICULTIES: usize = 8;
const MAX_PUBLIC_TAGS: usize = 16;
const MAX_PUBLIC_TAG_LENGTH: usize = 64;
const REQUIRED_MODEL_FILES: [&str; 4] = [
    "model.safetensors",
    "config.json",
    "generation_config.json",
    "tokenizer.json",
];

#[derive(Debug, Clone)]
pub struct AdapterContext {
    pub runtime_root: PathBuf,
    pub models_root: PathBuf,
    pub jobs_root: PathBuf,
    pub source_path: PathBuf,
    pub source_commit: String,
    pub model_path: PathBuf,
    pub model_version: String,
    pub model_source: String,
    pub lora_path: Option<PathBuf>,
    pub lora_id: Option<String>,
    pub lora_version: Option<String>,
    pub lora_source: Option<String>,
    pub device: String,
    pub precision: String,
    pub repair_generated_output: bool,
    pub gpu_name: Option<String>,
    pub gpu_memory_total_mb: Option<u64>,
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductionWorkerStartCommand {
    pub protocol_version: u16,
    #[serde(rename = "type")]
    pub message_type: &'static str,
    pub job_id: String,
    pub source_path: String,
    pub source_commit: String,
    pub model_path: String,
    pub models_root: String,
    pub model_id: String,
    pub model_version: String,
    pub model_source: String,
    pub lora_path: Option<String>,
    pub lora_id: Option<String>,
    pub lora_version: Option<String>,
    pub lora_source: Option<String>,
    pub gpu_name: Option<String>,
    pub gpu_memory_total_mb: Option<u64>,
    pub driver_version: Option<String>,
    pub audio_path: String,
    pub reference_beatmap_path: Option<String>,
    pub background_image_path: Option<String>,
    pub video_path: Option<String>,
    pub video_start_time_ms: i64,
    pub output_path: String,
    pub config: ProductionInferenceConfig,
    pub configs: Vec<ProductionInferenceConfig>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProductionInferenceConfig {
    pub config_name: &'static str,
    pub difficulty_id: String,
    pub difficulty_name: String,
    pub gamemode: u8,
    pub difficulty: f64,
    pub seed: u32,
    pub descriptors: Vec<String>,
    pub negative_descriptors: Vec<String>,
    pub title: String,
    pub artist: String,
    pub request_schema_version: u8,
    pub creator: Option<String>,
    pub title_unicode: Option<String>,
    pub artist_unicode: Option<String>,
    pub source: Option<String>,
    pub tags: Vec<String>,
    pub approach_rate: Option<f64>,
    pub circle_size: Option<f64>,
    pub hp_drain_rate: Option<f64>,
    pub overall_difficulty: Option<f64>,
    pub slider_multiplier: Option<f64>,
    pub slider_tick_rate: Option<f64>,
    pub hitsounded: bool,
    pub device: String,
    pub precision: String,
    pub repair_generated_output: bool,
}

fn legacy_difficulty(input: &StartJobInput) -> DifficultyRequest {
    DifficultyRequest {
        id: "difficulty-1".into(),
        name: format!("AI {:.1}s", input.difficulty),
        difficulty: input.difficulty,
        seed: input.seed,
        descriptors: input.descriptors.clone(),
        negative_descriptors: input.negative_descriptors.clone(),
        approach_rate: input.approach_rate,
        circle_size: input.circle_size,
        hp_drain_rate: None,
        overall_difficulty: None,
        slider_multiplier: None,
        slider_tick_rate: None,
        hitsounded: input.hitsounded,
    }
}

fn requested_difficulties(input: &StartJobInput) -> Vec<DifficultyRequest> {
    if input.difficulties.is_empty() {
        vec![legacy_difficulty(input)]
    } else {
        input.difficulties.clone()
    }
}

fn model_config_name(model_id: &str) -> Result<&'static str, String> {
    match model_id {
        "mapperatorinator-v30-standard" => Ok("v30"),
        "mapperatorinator-v31-standard" => Ok("v31"),
        "mapperatorinator-v32-mini-standard" => Ok("v32-mini"),
        packages::STANDARD_MODEL_ID => Ok("v32"),
        _ => Err("Unknown or unsupported managed model ID".into()),
    }
}

fn validate_text(value: &str, label: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.chars().count() > 200 {
        return Err(format!("{label} must contain between 1 and 200 characters"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} cannot contain control characters"));
    }
    Ok(())
}

fn validate_descriptors(values: &[String], label: &str) -> Result<(), String> {
    if values.len() > MAX_DESCRIPTOR_COUNT {
        return Err(format!(
            "{label} accepts at most {MAX_DESCRIPTOR_COUNT} values"
        ));
    }
    let mut normalized = std::collections::HashSet::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.chars().count() > MAX_DESCRIPTOR_LENGTH {
            return Err(format!(
                "Each {label} value must contain between 1 and {MAX_DESCRIPTOR_LENGTH} characters"
            ));
        }
        if trimmed.chars().any(char::is_control) || trimmed.contains([',', '[', ']', '"']) {
            return Err(format!("{label} contains an unsupported character"));
        }
        if !normalized.insert(trimmed.to_lowercase()) {
            return Err(format!("{label} contains a duplicate value"));
        }
    }
    Ok(())
}

fn validate_rating(value: Option<f64>, label: &str) -> Result<(), String> {
    if let Some(value) = value
        && (!value.is_finite() || !(0.0..=10.0).contains(&value))
    {
        return Err(format!("{label} must be between 0 and 10"));
    }
    Ok(())
}

fn validate_optional_text(value: Option<&str>, label: &str) -> Result<(), String> {
    if let Some(value) = value {
        if value.chars().any(char::is_control) {
            return Err(format!("{label} cannot contain control characters"));
        }
        if !value.trim().is_empty() {
            validate_text(value, label)?;
        }
    }
    Ok(())
}

fn validate_public_tags(tags: &[String]) -> Result<(), String> {
    if tags.len() > MAX_PUBLIC_TAGS {
        return Err(format!("Tags accepts at most {MAX_PUBLIC_TAGS} values"));
    }
    let mut seen = std::collections::HashSet::new();
    for tag in tags {
        let tag = tag.trim();
        if tag.is_empty()
            || tag.chars().count() > MAX_PUBLIC_TAG_LENGTH
            || tag.chars().any(|character| {
                character.is_whitespace()
                    || character.is_control()
                    || matches!(character, ':' | '=' | '[' | ']')
            })
            || !seen.insert(tag.to_lowercase())
        {
            return Err("Tags must be unique, single words of 1 to 64 safe characters".into());
        }
    }
    Ok(())
}

fn validate_slider(value: Option<f64>, label: &str) -> Result<(), String> {
    if let Some(value) = value
        && (!value.is_finite() || !(0.1..=10.0).contains(&value))
    {
        return Err(format!("{label} must be between 0.1 and 10"));
    }
    Ok(())
}

pub fn validate_domain(input: &StartJobInput) -> Result<(), String> {
    if !matches!(input.request_schema_version, 1 | 2) {
        return Err("Unsupported request schema version".into());
    }
    validate_text(&input.title, "Title")?;
    validate_text(&input.artist, "Artist")?;
    validate_optional_text(input.creator.as_deref(), "Creator")?;
    validate_optional_text(input.title_unicode.as_deref(), "TitleUnicode")?;
    validate_optional_text(input.artist_unicode.as_deref(), "ArtistUnicode")?;
    validate_optional_text(input.source.as_deref(), "Source")?;
    validate_public_tags(&input.tags)?;
    if input.request_schema_version == 1
        && (input.creator.is_some()
            || input.title_unicode.is_some()
            || input.artist_unicode.is_some()
            || input.source.is_some()
            || !input.tags.is_empty())
    {
        return Err("0.2.0 metadata requires request schema version 2".into());
    }
    let difficulties = requested_difficulties(input);
    if difficulties.is_empty() || difficulties.len() > MAX_DIFFICULTIES {
        return Err(format!(
            "A beatmap set must contain 1 to {MAX_DIFFICULTIES} difficulties"
        ));
    }
    if input.gamemode != 0 {
        return Err("The MVP currently supports osu!standard (gamemode 0) only".into());
    }
    if !packages::builtin_manifest()
        .packages
        .iter()
        .any(|package| package.kind == packages::PackageKind::Model && package.id == input.model)
    {
        return Err("Unknown or unsupported managed model ID".into());
    }
    let mut ids = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    for difficulty in &difficulties {
        validate_text(&difficulty.id, "Difficulty id")?;
        validate_text(&difficulty.name, "Difficulty name")?;
        if !ids.insert(difficulty.id.trim().to_lowercase()) {
            return Err("Difficulty ids must be unique".into());
        }
        if !names.insert(difficulty.name.trim().to_lowercase()) {
            return Err("Difficulty names must be unique".into());
        }
        let unsupported_target_difficulty = matches!(
            input.model.as_str(),
            "mapperatorinator-v30-standard" | "mapperatorinator-v31-standard"
        );
        if !difficulty.difficulty.is_finite()
            || !(1.0..=8.0).contains(&difficulty.difficulty)
                && !(unsupported_target_difficulty && difficulty.difficulty == 0.0)
        {
            return Err("Difficulty must be between 1.0 and 8.0, or 0 for a model without target difficulty conditioning".into());
        }
        if difficulty.seed > MAX_SEED {
            return Err(format!("Seed must be between 0 and {MAX_SEED}"));
        }
        validate_descriptors(&difficulty.descriptors, "Descriptors")?;
        validate_descriptors(&difficulty.negative_descriptors, "Negative descriptors")?;
        if unsupported_target_difficulty && difficulty.difficulty != 0.0 {
            return Err(format!(
                "{} does not support target difficulty; use 0 for no difficulty conditioning",
                input.model
            ));
        }
        if input.model == "mapperatorinator-v30-standard"
            && (!difficulty.descriptors.is_empty()
                || !difficulty.negative_descriptors.is_empty()
                || difficulty.hitsounded)
        {
            return Err("V30 does not support descriptors or hitsound conditioning".into());
        }
        let positives = difficulty
            .descriptors
            .iter()
            .map(|value| value.trim().to_lowercase())
            .collect::<std::collections::HashSet<_>>();
        if difficulty
            .negative_descriptors
            .iter()
            .any(|value| positives.contains(&value.trim().to_lowercase()))
        {
            return Err("A descriptor cannot be both positive and negative".into());
        }
        validate_rating(difficulty.approach_rate, "Approach rate")?;
        validate_rating(difficulty.circle_size, "Circle size")?;
        validate_rating(difficulty.hp_drain_rate, "HP drain rate")?;
        validate_rating(difficulty.overall_difficulty, "Overall difficulty")?;
        validate_slider(difficulty.slider_multiplier, "Slider multiplier")?;
        validate_slider(difficulty.slider_tick_rate, "Slider tick rate")?;
        if input.request_schema_version == 1
            && (difficulty.hp_drain_rate.is_some()
                || difficulty.overall_difficulty.is_some()
                || difficulty.slider_multiplier.is_some()
                || difficulty.slider_tick_rate.is_some())
        {
            return Err("0.2.0 difficulty settings require request schema version 2".into());
        }
    }
    validate_input_file(
        Path::new(&input.audio_file),
        "audio",
        &["mp3", "wav", "ogg", "m4a", "flac"],
    )?;
    if let Some(path) = input.reference_beatmap.as_deref() {
        if input.model != packages::STANDARD_MODEL_ID {
            return Err("Reference timing is not yet verified for this model".into());
        }
        validate_input_file(Path::new(path), "reference beatmap", &["osu"])?;
    }
    if let Some(path) = input.background_image.as_deref() {
        inspect_background_image(Path::new(path))?;
    }
    validate_video_start_time(input.video_start_time_ms)?;
    if let Some(path) = input.video_file.as_deref() {
        inspect_video(Path::new(path))?;
    } else if input.video_start_time_ms != 0 {
        return Err("Video start time requires a selected video".into());
    }
    if !matches!(
        input.scenario.as_str(),
        "success" | "failure" | "oom" | "hang" | "crash" | "malformed"
    ) {
        return Err("Unknown mock worker scenario".into());
    }
    Ok(())
}

fn validate_input_file(path: &Path, label: &str, extensions: &[&str]) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("Selected {label} file does not exist"));
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !extensions.contains(&extension.as_str()) {
        return Err(format!("Unsupported {label} file type"));
    }
    Ok(())
}

fn canonical(path: &Path, label: &str) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|error| format!("Could not resolve {label}: {error}"))
}

fn canonical_managed_child(path: &Path, root: &Path, label: &str) -> Result<PathBuf, String> {
    let root = canonical(root, &format!("managed {label} root"))?;
    let path = canonical(path, label)?;
    if !path.starts_with(&root) {
        return Err(format!(
            "{label} is outside the application-managed directory"
        ));
    }
    Ok(path)
}

fn path_string(path: &Path) -> String {
    let value = path.to_string_lossy();
    if let Some(path) = value.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{path}")
    } else if let Some(path) = value.strip_prefix("\\\\?\\") {
        path.into()
    } else {
        value.into_owned()
    }
}

pub fn build(
    job_id: &str,
    input: &StartJobInput,
    context: &AdapterContext,
) -> Result<ProductionWorkerStartCommand, String> {
    validate_domain(input)?;
    let config_name = model_config_name(&input.model)?;
    let expected_source =
        format!("https://huggingface.co/OliBomby/Mapperatorinator-{config_name}/tree/");
    if !context.model_source.starts_with(&expected_source) {
        return Err("Resolved model source does not match the selected model".into());
    }
    if input
        .model_version
        .as_deref()
        .is_some_and(|version| version != context.model_version)
    {
        return Err("Requested model version differs from the resolved managed model".into());
    }
    if input
        .model_source
        .as_deref()
        .is_some_and(|source| source != context.model_source)
    {
        return Err("Requested model source differs from the resolved managed model".into());
    }
    if job_id.is_empty()
        || job_id.len() > 128
        || !job_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
    {
        return Err("Job id contains unsupported characters".into());
    }
    if !matches!(context.device.as_str(), "cuda" | "cpu" | "auto") {
        return Err("Unsupported inference device".into());
    }
    if !matches!(context.precision.as_str(), "fp16" | "bf16" | "fp32") {
        return Err("Unsupported inference precision".into());
    }

    let source_path = canonical_managed_child(
        &context.source_path,
        &context.runtime_root,
        "Mapperatorinator source",
    )?;
    if !source_path.join("inference.py").is_file()
        || !source_path.join(".beatforge-install.json").is_file()
    {
        return Err("Managed Mapperatorinator source is incomplete".into());
    }
    let model_path =
        canonical_managed_child(&context.model_path, &context.models_root, "model package")?;
    let missing = REQUIRED_MODEL_FILES
        .iter()
        .filter(|name| !model_path.join(name).is_file())
        .copied()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!("Managed model is missing {}", missing.join(", ")));
    }
    let lora_path = match (
        &input.lora,
        &context.lora_path,
        &context.lora_id,
        &context.lora_version,
        &context.lora_source,
    ) {
        (None, None, None, None, None) => None,
        (Some(id), Some(path), Some(resolved_id), Some(version), Some(source)) => {
            if id != resolved_id
                || input.lora_version.as_deref() != Some(version.as_str())
                || input.lora_source.as_deref() != Some(source.as_str())
                || packages::lora_compatible_base(id)
                    .as_ref()
                    .map(|(base, _)| base.as_str())
                    != Some(input.model.as_str())
            {
                return Err("LoRA identity or base-model compatibility changed".into());
            }
            let actual = canonical_managed_child(path, &context.models_root, "LoRA package")?;
            let expected = canonical(
                &context.models_root.join(id).join(version),
                "pinned LoRA package",
            )?;
            if actual != expected {
                return Err("LoRA path does not match the pinned managed package".into());
            }
            for name in ["adapter_config.json", "adapter_model.safetensors"] {
                if !actual.join(name).is_file() {
                    return Err(format!("Managed LoRA is missing {name}"));
                }
            }
            if input.model == packages::STANDARD_MODEL_ID
                && !actual.join("mapperatorinator_lora_metadata.json").is_file()
            {
                return Err("Managed V32 LoRA is missing checkpoint metadata".into());
            }
            Some(actual)
        }
        _ => return Err("LoRA request is missing a pinned managed package".into()),
    };

    let jobs_root = canonical(&context.jobs_root, "managed jobs root")?;
    let output_path = jobs_root.join(job_id);
    fs::create_dir_all(&output_path)
        .map_err(|error| format!("Could not create managed job output: {error}"))?;
    let output_path = canonical_managed_child(&output_path, &jobs_root, "job output")?;
    let audio_path = canonical(Path::new(&input.audio_file), "audio file")?;
    let reference_beatmap_path = input
        .reference_beatmap
        .as_deref()
        .map(|path| canonical(Path::new(path), "reference beatmap"))
        .transpose()?;
    let background_image_path = input
        .background_image
        .as_deref()
        .map(|path| -> Result<PathBuf, String> {
            let source = canonical(Path::new(path), "background image")?;
            let info = inspect_background_image(&source)?;
            let extension = if info.format == "png" { "png" } else { "jpg" };
            let assets = output_path.join("assets");
            fs::create_dir_all(&assets).map_err(|error| {
                format!("Could not create managed background directory: {error}")
            })?;
            let destination = assets.join(format!("beatforge-background.{extension}"));
            fs::copy(&source, &destination)
                .map_err(|error| format!("Could not stage background image: {error}"))?;
            if let Err(error) = inspect_background_image(&destination) {
                let _ = fs::remove_file(&destination);
                return Err(format!(
                    "Staged background image failed verification: {error}"
                ));
            }
            canonical_managed_child(&destination, &output_path, "staged background image")
        })
        .transpose()?;
    let video_path = input
        .video_file
        .as_deref()
        .map(|path| -> Result<PathBuf, String> {
            let source = canonical(Path::new(path), "video")?;
            let info = inspect_video(&source)?;
            let assets = output_path.join("assets");
            fs::create_dir_all(&assets)
                .map_err(|error| format!("Could not create managed video directory: {error}"))?;
            let destination = assets.join(format!("beatforge-video.{}", info.format));
            fs::copy(&source, &destination)
                .map_err(|error| format!("Could not stage video: {error}"))?;
            if let Err(error) = inspect_video(&destination) {
                let _ = fs::remove_file(&destination);
                return Err(format!("Staged video failed verification: {error}"));
            }
            canonical_managed_child(&destination, &output_path, "staged video")
        })
        .transpose()?;

    let configs = requested_difficulties(input)
        .into_iter()
        .map(|difficulty| ProductionInferenceConfig {
            config_name,
            difficulty_id: difficulty.id.trim().into(),
            difficulty_name: difficulty.name.trim().into(),
            gamemode: input.gamemode,
            difficulty: difficulty.difficulty,
            seed: difficulty.seed,
            descriptors: difficulty
                .descriptors
                .into_iter()
                .map(|value| value.trim().into())
                .collect(),
            negative_descriptors: difficulty
                .negative_descriptors
                .into_iter()
                .map(|value| value.trim().into())
                .collect(),
            title: input.title.trim().into(),
            artist: input.artist.trim().into(),
            request_schema_version: input.request_schema_version,
            creator: input
                .creator
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            title_unicode: input
                .title_unicode
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            artist_unicode: input
                .artist_unicode
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            source: input
                .source
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            tags: input.tags.iter().map(|tag| tag.trim().to_owned()).collect(),
            approach_rate: difficulty.approach_rate,
            circle_size: difficulty.circle_size,
            hp_drain_rate: difficulty.hp_drain_rate,
            overall_difficulty: difficulty.overall_difficulty,
            slider_multiplier: difficulty.slider_multiplier,
            slider_tick_rate: difficulty.slider_tick_rate,
            hitsounded: difficulty.hitsounded,
            device: context.device.clone(),
            precision: context.precision.clone(),
            repair_generated_output: context.repair_generated_output,
        })
        .collect::<Vec<_>>();
    let config = configs[0].clone();

    Ok(ProductionWorkerStartCommand {
        protocol_version: PROTOCOL_VERSION,
        message_type: "start_job",
        job_id: job_id.into(),
        source_path: path_string(&source_path),
        source_commit: context.source_commit.clone(),
        model_path: path_string(&model_path),
        models_root: path_string(&canonical(&context.models_root, "managed model root")?),
        model_id: input.model.clone(),
        model_version: context.model_version.clone(),
        model_source: context.model_source.clone(),
        lora_path: lora_path.as_deref().map(path_string),
        lora_id: context.lora_id.clone(),
        lora_version: context.lora_version.clone(),
        lora_source: context.lora_source.clone(),
        gpu_name: context.gpu_name.clone(),
        gpu_memory_total_mb: context.gpu_memory_total_mb,
        driver_version: context.driver_version.clone(),
        audio_path: path_string(&audio_path),
        reference_beatmap_path: reference_beatmap_path.as_deref().map(path_string),
        background_image_path: background_image_path.as_deref().map(path_string),
        video_path: video_path.as_deref().map(path_string),
        video_start_time_ms: input.video_start_time_ms,
        output_path: path_string(&output_path),
        config,
        configs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture() -> (PathBuf, StartJobInput, AdapterContext) {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("beatforge-adapter-{suffix}"));
        let runtime_root = root.join("runtime");
        let models_root = root.join("models");
        let jobs_root = root.join("jobs");
        let source_path = runtime_root.join("mapperatorinator").join("commit");
        let model_path = models_root.join("standard");
        fs::create_dir_all(&source_path).unwrap();
        fs::create_dir_all(&model_path).unwrap();
        fs::create_dir_all(&jobs_root).unwrap();
        fs::write(source_path.join("inference.py"), "").unwrap();
        fs::write(source_path.join(".beatforge-install.json"), "{}").unwrap();
        for name in REQUIRED_MODEL_FILES {
            fs::write(model_path.join(name), "fixture").unwrap();
        }
        let audio = root.join("song.mp3");
        fs::write(&audio, "fixture").unwrap();
        let input = StartJobInput {
            request_schema_version: 1,
            title: "Song".into(),
            artist: "Artist".into(),
            creator: None,
            title_unicode: None,
            artist_unicode: None,
            source: None,
            tags: vec![],
            audio_file: path_string(&audio),
            model: packages::STANDARD_MODEL_ID.into(),
            model_version: None,
            model_source: None,
            lora: None,
            lora_version: None,
            lora_source: None,
            difficulty: 5.2,
            difficulties: vec![],
            gamemode: 0,
            seed: 12345,
            descriptors: vec!["skillset/jumps".into()],
            negative_descriptors: vec![],
            reference_beatmap: None,
            background_image: None,
            video_file: None,
            video_start_time_ms: 0,
            approach_rate: Some(9.0),
            circle_size: Some(4.0),
            hitsounded: true,
            scenario: "success".into(),
        };
        let context = AdapterContext {
            runtime_root,
            models_root,
            jobs_root,
            source_path,
            source_commit: "commit".into(),
            model_path,
            model_version: "32.test".into(),
            model_source: "https://huggingface.co/OliBomby/Mapperatorinator-v32/tree/test".into(),
            lora_path: None,
            lora_id: None,
            lora_version: None,
            lora_source: None,
            device: "cuda".into(),
            precision: "fp16".into(),
            repair_generated_output: true,
            gpu_name: Some("Fixture GPU".into()),
            gpu_memory_total_mb: Some(8192),
            driver_version: Some("999.0".into()),
        };
        (root, input, context)
    }

    #[test]
    fn builds_only_resolved_managed_paths_and_whitelisted_config() {
        let (root, input, context) = fixture();
        let command = build("BF-test_1", &input, &context).unwrap();
        assert_eq!(command.config.difficulty_name, "AI 5.2s");
        assert_eq!(command.config.gamemode, 0);
        assert_eq!(command.config.seed, 12345);
        assert!(command.config.repair_generated_output);
        assert_eq!(command.gpu_name.as_deref(), Some("Fixture GPU"));
        assert_eq!(command.gpu_memory_total_mb, Some(8192));
        assert_eq!(command.driver_version.as_deref(), Some("999.0"));
        assert_eq!(command.model_id, packages::STANDARD_MODEL_ID);
        assert_eq!(command.model_source, context.model_source);
        assert!(Path::new(&command.audio_path).is_absolute());
        assert!(
            Path::new(&command.model_path)
                .canonicalize()
                .unwrap()
                .starts_with(context.models_root.canonicalize().unwrap())
        );
        assert!(
            Path::new(&command.output_path)
                .canonicalize()
                .unwrap()
                .starts_with(context.jobs_root.canonicalize().unwrap())
        );
        assert!(!command.source_path.starts_with("\\\\?\\"));
        assert!(!command.model_path.starts_with("\\\\?\\"));
        assert!(!command.audio_path.starts_with("\\\\?\\"));
        assert!(!command.output_path.starts_with("\\\\?\\"));
        let json = serde_json::to_value(command).unwrap();
        assert!(json.get("scenario").is_none());
        assert!(json.get("model").is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn routes_catalog_models_and_rejects_unsupported_controls() {
        let (root, mut input, mut context) = fixture();
        input.model = "mapperatorinator-v30-standard".into();
        assert!(
            validate_domain(&input)
                .unwrap_err()
                .contains("target difficulty")
        );
        input.difficulty = 0.0;
        input.hitsounded = false;
        input.descriptors.clear();
        input.negative_descriptors.clear();
        context.model_version = "30.test".into();
        context.model_source =
            "https://huggingface.co/OliBomby/Mapperatorinator-v30/tree/test".into();
        let command = build("BF-v30", &input, &context).unwrap();
        assert_eq!(command.config.config_name, "v30");
        assert_eq!(command.model_id, input.model);
        assert_eq!(command.model_source, context.model_source);

        input.model = "mapperatorinator-v31-standard".into();
        context.model_version = "31.test".into();
        context.model_source =
            "https://huggingface.co/OliBomby/Mapperatorinator-v31/tree/test".into();
        let command = build("BF-v31", &input, &context).unwrap();
        assert_eq!(command.config.config_name, "v31");

        input.model = "mapperatorinator-v32-mini-standard".into();
        input.difficulty = 4.5;
        context.model_version = "32-mini.test".into();
        context.model_source =
            "https://huggingface.co/OliBomby/Mapperatorinator-v32-mini/tree/test".into();
        let command = build("BF-v32-mini", &input, &context).unwrap();
        assert_eq!(command.config.config_name, "v32-mini");

        input.model = "user-supplied-checkpoint".into();
        assert!(validate_domain(&input).unwrap_err().contains("Unknown"));
        input.model = packages::STANDARD_MODEL_ID.into();
        input.model_version = Some("32.unrelated".into());
        context.model_source =
            "https://huggingface.co/OliBomby/Mapperatorinator-v32/tree/test".into();
        assert!(
            build("BF-wrong-version", &input, &context)
                .unwrap_err()
                .contains("version differs")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn forwards_raw_output_preference_to_the_worker() {
        let (root, input, mut context) = fixture();
        context.repair_generated_output = false;

        let command = build("BF-raw-output", &input, &context).unwrap();

        assert!(!command.config.repair_generated_output);
        assert_eq!(
            serde_json::to_value(command).unwrap()["config"]["repair_generated_output"],
            false
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn builds_an_ordered_multi_difficulty_set() {
        let (root, mut input, context) = fixture();
        input.difficulties = vec![
            DifficultyRequest {
                id: "normal".into(),
                name: "Normal".into(),
                difficulty: 2.5,
                seed: 11,
                descriptors: vec![],
                negative_descriptors: vec![],
                approach_rate: Some(7.0),
                circle_size: Some(4.0),
                hp_drain_rate: None,
                overall_difficulty: None,
                slider_multiplier: None,
                slider_tick_rate: None,
                hitsounded: true,
            },
            DifficultyRequest {
                id: "insane".into(),
                name: "Insane".into(),
                difficulty: 6.2,
                seed: 22,
                descriptors: vec!["skillset/streams".into()],
                negative_descriptors: vec![],
                approach_rate: Some(9.5),
                circle_size: Some(4.2),
                hp_drain_rate: None,
                overall_difficulty: None,
                slider_multiplier: None,
                slider_tick_rate: None,
                hitsounded: false,
            },
        ];

        let command = build("BF-set", &input, &context).unwrap();

        assert_eq!(command.configs.len(), 2);
        assert_eq!(command.config.difficulty_name, "Normal");
        assert_eq!(command.configs[1].difficulty_id, "insane");
        assert_eq!(command.configs[1].difficulty, 6.2);
        assert_eq!(command.configs[1].seed, 22);
        assert!(!command.configs[1].hitsounded);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn forwards_v020_metadata_and_independent_difficulty_settings() {
        let (root, mut input, context) = fixture();
        input.request_schema_version = 2;
        input.creator = Some("  Human Mapper  ".into());
        input.title_unicode = Some("原文歌名".into());
        input.artist_unicode = Some("原文歌手".into());
        input.source = Some("Game".into());
        input.tags = vec!["electronic".into()];
        let mut first = legacy_difficulty(&input);
        first.hp_drain_rate = Some(6.0);
        first.overall_difficulty = Some(8.5);
        first.slider_multiplier = Some(1.6);
        first.slider_tick_rate = Some(2.0);
        let mut second = first.clone();
        second.id = "difficulty-2".into();
        second.name = "Hard".into();
        second.hp_drain_rate = Some(4.0);
        second.slider_multiplier = None;
        input.difficulties = vec![first, second];

        let command = build("BF-v020", &input, &context).unwrap();
        assert_eq!(command.protocol_version, 2);
        assert_eq!(command.configs[0].creator.as_deref(), Some("Human Mapper"));
        assert_eq!(
            command.configs[1].title_unicode.as_deref(),
            Some("原文歌名")
        );
        assert_eq!(command.configs[0].slider_multiplier, Some(1.6));
        assert_eq!(command.configs[1].slider_multiplier, None);
        assert_eq!(command.configs[1].hp_drain_rate, Some(4.0));
        assert_eq!(command.configs[0].tags, vec!["electronic"]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_invalid_v020_fields_before_creating_output() {
        let (root, mut input, context) = fixture();
        input.request_schema_version = 2;
        input.tags = vec!["seed=42".into()];
        assert!(validate_domain(&input).unwrap_err().contains("Tags"));
        input.tags.clear();
        input.creator = Some("bad\ncreator".into());
        assert!(validate_domain(&input).unwrap_err().contains("Creator"));
        input.creator = None;
        let mut difficulty = legacy_difficulty(&input);
        difficulty.slider_multiplier = Some(f64::NAN);
        input.difficulties = vec![difficulty];
        assert!(
            validate_domain(&input)
                .unwrap_err()
                .contains("Slider multiplier")
        );
        assert!(!context.jobs_root.join("BF-invalid").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn validates_and_stages_a_background_under_the_job_root() {
        let (root, mut input, context) = fixture();
        let background = root.join("cover.png");
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bytes.extend_from_slice(&1920_u32.to_be_bytes());
        bytes.extend_from_slice(&1080_u32.to_be_bytes());
        bytes.extend_from_slice(b"\x08\x02\0\0\0crc\0\0\0\0IENDcrc");
        fs::write(&background, bytes).unwrap();
        input.background_image = Some(path_string(&background));

        let command = build("BF-background", &input, &context).unwrap();
        let staged = PathBuf::from(command.background_image_path.unwrap());

        assert_eq!(staged.file_name().unwrap(), "beatforge-background.png");
        assert!(staged.is_file());
        assert!(
            staged.canonicalize().unwrap().starts_with(
                context
                    .jobs_root
                    .canonicalize()
                    .unwrap()
                    .join("BF-background")
            )
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn includes_only_compatible_managed_lora_in_worker_command() {
        let (root, mut input, mut context) = fixture();
        let id = "mapperatorinator-v32-lora-voxell";
        let version = "32-voxell.39b5408d";
        let source = "https://huggingface.co/OliBomby/Mapperatorinator-v32-LoRA-Voxell/tree/39b5408d39bf702068c71b93feda41713674bb32";
        let path = context.models_root.join(id).join(version);
        fs::create_dir_all(&path).unwrap();
        for name in [
            "adapter_config.json",
            "adapter_model.safetensors",
            "mapperatorinator_lora_metadata.json",
        ] {
            fs::write(path.join(name), "fixture").unwrap();
        }
        input.lora = Some(id.into());
        input.lora_version = Some(version.into());
        input.lora_source = Some(source.into());
        context.lora_id = Some(id.into());
        context.lora_version = Some(version.into());
        context.lora_source = Some(source.into());
        context.lora_path = Some(path.clone());
        let command = build("BF-lora", &input, &context).unwrap();
        assert_eq!(command.lora_id.as_deref(), Some(id));
        assert_eq!(
            command.lora_path.as_deref(),
            Some(path_string(&path.canonicalize().unwrap()).as_str())
        );
        input.model = "mapperatorinator-v32-mini-standard".into();
        context.model_source =
            "https://huggingface.co/OliBomby/Mapperatorinator-v32-mini/tree/test".into();
        assert!(
            build("BF-wrong-base", &input, &context)
                .unwrap_err()
                .contains("compatibility")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn validates_and_stages_video_with_a_bounded_start_time() {
        let (root, mut input, context) = fixture();
        let background = root.join("cover.png");
        let mut background_bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        background_bytes.extend_from_slice(&1920_u32.to_be_bytes());
        background_bytes.extend_from_slice(&1080_u32.to_be_bytes());
        background_bytes.extend_from_slice(b"\x08\x02\0\0\0crc\0\0\0\0IENDcrc");
        fs::write(&background, background_bytes).unwrap();
        let video = root.join("clip.mp4");
        fs::write(&video, b"\x00\x00\x00\x18ftypisomvideo fixture").unwrap();
        input.background_image = Some(path_string(&background));
        input.video_file = Some(path_string(&video));
        input.video_start_time_ms = 1_250;

        let command = build("BF-video", &input, &context).unwrap();
        let staged = PathBuf::from(command.video_path.unwrap());

        assert_eq!(staged.file_name().unwrap(), "beatforge-video.mp4");
        assert_eq!(command.video_start_time_ms, 1_250);
        assert!(PathBuf::from(command.background_image_path.unwrap()).is_file());
        assert!(staged.is_file());
        assert!(
            staged
                .canonicalize()
                .unwrap()
                .starts_with(context.jobs_root.canonicalize().unwrap().join("BF-video"))
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_duplicate_difficulty_names() {
        let (root, mut input, context) = fixture();
        let first = legacy_difficulty(&input);
        input.difficulties = vec![
            first.clone(),
            DifficultyRequest {
                id: "other".into(),
                ..first
            },
        ];

        let error = build("BF-set", &input, &context).unwrap_err();

        assert!(error.contains("names must be unique"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_non_standard_and_ambiguous_descriptors() {
        let (root, mut input, context) = fixture();
        input.gamemode = 3;
        assert!(
            build("BF-test", &input, &context)
                .unwrap_err()
                .contains("gamemode 0")
        );
        input.gamemode = 0;
        input.negative_descriptors = input.descriptors.clone();
        assert!(
            build("BF-test", &input, &context)
                .unwrap_err()
                .contains("both positive and negative")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_model_outside_managed_root() {
        let (root, input, mut context) = fixture();
        context.model_path = root.join("outside-model");
        fs::create_dir_all(&context.model_path).unwrap();
        for name in REQUIRED_MODEL_FILES {
            fs::write(context.model_path.join(name), "fixture").unwrap();
        }
        assert!(
            build("BF-test", &input, &context)
                .unwrap_err()
                .contains("outside")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn serializes_windows_extended_paths_for_third_party_libraries() {
        assert_eq!(
            path_string(Path::new(r"\\?\C:\Beatforge\runtime")),
            r"C:\Beatforge\runtime"
        );
        assert_eq!(
            path_string(Path::new(r"\\?\UNC\server\share\model")),
            r"\\server\share\model"
        );
    }
}
