use crate::{
    protocol::StartJobInput,
    validation::{IssueSeverity, ValidationReport, ValidationStatus},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRecord {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub audio_file: String,
    pub model: String,
    pub model_version: Option<String>,
    pub model_source: Option<String>,
    #[serde(default)]
    pub lora: Option<String>,
    #[serde(default)]
    pub lora_version: Option<String>,
    #[serde(default)]
    pub lora_source: Option<String>,
    pub difficulty: f64,
    pub difficulty_count: usize,
    pub status: String,
    pub progress: u8,
    pub stage: String,
    pub error_message: Option<String>,
    pub output_path: Option<String>,
    #[serde(default)]
    pub output_available: bool,
    pub scenario: String,
    pub created_at: String,
    pub provenance: Option<serde_json::Value>,
    pub validation_report: Option<ValidationReport>,
    pub comparison_source_job_id: Option<String>,
}

fn has_column(connection: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| error.to_string())?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| error.to_string())?;
    Ok(columns
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?
        .iter()
        .any(|existing| existing == column))
}

pub fn migrate(connection: &Connection) -> Result<(), String> {
    let applied: Option<i64> = connection
        .query_row(
            "SELECT version FROM schema_migrations WHERE version = 2",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    if applied.is_none() {
        connection
            .execute_batch(
                "ALTER TABLE jobs ADD COLUMN title TEXT NOT NULL DEFAULT '';
                 ALTER TABLE jobs ADD COLUMN artist TEXT NOT NULL DEFAULT '';
                 ALTER TABLE jobs ADD COLUMN audio_file TEXT NOT NULL DEFAULT '';
                 ALTER TABLE jobs ADD COLUMN model TEXT NOT NULL DEFAULT '';
                 ALTER TABLE jobs ADD COLUMN difficulty REAL NOT NULL DEFAULT 0;
                 ALTER TABLE jobs ADD COLUMN progress INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE jobs ADD COLUMN stage TEXT NOT NULL DEFAULT '';
                 ALTER TABLE jobs ADD COLUMN error_message TEXT;
                 ALTER TABLE jobs ADD COLUMN output_path TEXT;
                 ALTER TABLE jobs ADD COLUMN scenario TEXT NOT NULL DEFAULT 'success';
                 ALTER TABLE jobs ADD COLUMN worker_pid INTEGER;
                 INSERT INTO schema_migrations(version) VALUES (2);",
            )
            .map_err(|error| error.to_string())?;
    }
    // Migration versions are shared with the package tables. Older databases
    // may therefore contain version 3 even though this jobs column was never
    // added. The schema itself is the source of truth for this additive repair.
    if !has_column(connection, "jobs", "validation_report_json")? {
        connection
            .execute(
                "ALTER TABLE jobs ADD COLUMN validation_report_json TEXT",
                [],
            )
            .map_err(|error| error.to_string())?;
    }
    connection
        .execute(
            "INSERT OR IGNORE INTO schema_migrations(version) VALUES (3)",
            [],
        )
        .map_err(|error| error.to_string())?;
    connection
        .execute(
            "INSERT OR IGNORE INTO schema_migrations(version) VALUES (5)",
            [],
        )
        .map_err(|error| error.to_string())?;
    if !has_column(connection, "jobs", "comparison_source_job_id")? {
        connection
            .execute(
                "ALTER TABLE jobs ADD COLUMN comparison_source_job_id TEXT",
                [],
            )
            .map_err(|error| error.to_string())?;
    }
    connection
        .execute(
            "INSERT OR IGNORE INTO schema_migrations(version) VALUES (6)",
            [],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JobRecord> {
    let provenance = row
        .get::<_, Option<String>>(13)?
        .and_then(|value| serde_json::from_str(&value).ok());
    let validation_report = row
        .get::<_, Option<String>>(14)?
        .and_then(|value| serde_json::from_str(&value).ok());
    let output_path: Option<String> = row.get(10)?;
    let output_available = output_path
        .as_deref()
        .is_some_and(|path| Path::new(path).is_file());
    let saved_input = row
        .get::<_, Option<String>>(15)?
        .and_then(|value| serde_json::from_str::<StartJobInput>(&value).ok());
    let stored_model: String = row.get(4)?;
    let model = if stored_model.is_empty() {
        saved_input
            .as_ref()
            .map(|input| input.model.clone())
            .unwrap_or_default()
    } else {
        stored_model
    };
    let difficulty_count = saved_input
        .as_ref()
        .map(|input| input.difficulties.len().max(1))
        .unwrap_or(1);
    let model_version = saved_input
        .as_ref()
        .and_then(|input| input.model_version.clone())
        .or_else(|| {
            (model == crate::packages::STANDARD_MODEL_ID)
                .then(|| crate::packages::LEGACY_V32_VERSION.to_string())
        });
    let model_source = saved_input
        .as_ref()
        .and_then(|input| input.model_source.clone());
    let lora = saved_input.as_ref().and_then(|input| input.lora.clone());
    let lora_version = saved_input
        .as_ref()
        .and_then(|input| input.lora_version.clone());
    let lora_source = saved_input
        .as_ref()
        .and_then(|input| input.lora_source.clone());
    Ok(JobRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        artist: row.get(2)?,
        audio_file: row.get(3)?,
        model,
        model_version,
        model_source,
        lora,
        lora_version,
        lora_source,
        difficulty: row.get(5)?,
        difficulty_count,
        status: row.get(6)?,
        progress: row.get(7)?,
        stage: row.get(8)?,
        error_message: row.get(9)?,
        output_path,
        output_available,
        scenario: row.get(11)?,
        created_at: row.get(12)?,
        provenance,
        validation_report,
        comparison_source_job_id: row.get(16)?,
    })
}

const SELECT_JOB: &str = "SELECT id, title, artist, audio_file, model, difficulty, status, progress, stage, error_message, output_path, scenario, created_at, result_json, validation_report_json, request_json, comparison_source_job_id FROM jobs";

pub fn insert(
    connection: &Connection,
    id: &str,
    input: &StartJobInput,
) -> Result<JobRecord, String> {
    let request_json = serde_json::to_string(input).map_err(|error| error.to_string())?;
    connection
        .execute(
            "INSERT INTO jobs(id, status, request_json, title, artist, audio_file, model, difficulty, progress, stage, scenario)
             VALUES (?1, 'queued', ?2, ?3, ?4, ?5, ?6, ?7, 0, 'Waiting for worker', ?8)",
            params![id, request_json, input.title, input.artist, input.audio_file, input.model, input.difficulty, input.scenario],
        )
        .map_err(|error| error.to_string())?;
    get(connection, id)?.ok_or_else(|| "Created job could not be loaded".into())
}

pub fn insert_comparison(
    connection: &Connection,
    id: &str,
    input: &StartJobInput,
    source_job_id: &str,
) -> Result<JobRecord, String> {
    let request_json = serde_json::to_string(input).map_err(|error| error.to_string())?;
    connection
        .execute(
            "INSERT INTO jobs(id, status, request_json, title, artist, audio_file, model, difficulty, progress, stage, scenario, comparison_source_job_id)
             VALUES (?1, 'queued', ?2, ?3, ?4, ?5, ?6, ?7, 0, 'Waiting for worker', ?8, ?9)",
            params![id, request_json, input.title, input.artist, input.audio_file, input.model, input.difficulty, input.scenario, source_job_id],
        )
        .map_err(|error| error.to_string())?;
    get(connection, id)?.ok_or_else(|| "Created comparison job could not be loaded".into())
}

pub fn list(connection: &Connection) -> Result<Vec<JobRecord>, String> {
    let mut statement = connection
        .prepare(&format!("{SELECT_JOB} ORDER BY created_at DESC"))
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], from_row)
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

pub fn get(connection: &Connection, id: &str) -> Result<Option<JobRecord>, String> {
    connection
        .query_row(
            &format!("{SELECT_JOB} WHERE id = ?1"),
            params![id],
            from_row,
        )
        .optional()
        .map_err(|error| error.to_string())
}

pub fn get_input(connection: &Connection, id: &str) -> Result<Option<StartJobInput>, String> {
    let json: Option<String> = connection
        .query_row(
            "SELECT request_json FROM jobs WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    json.map(|value| serde_json::from_str(&value).map_err(|error| error.to_string()))
        .transpose()
}

pub fn active_ids(connection: &Connection) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("SELECT id FROM jobs WHERE status IN ('running', 'queued', 'validating')")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn update_state(
    connection: &Connection,
    id: &str,
    status: &str,
    progress: u8,
    stage: &str,
    error_message: Option<&str>,
    output_path: Option<&str>,
    worker_pid: Option<u32>,
) -> Result<(), String> {
    connection
        .execute(
            "UPDATE jobs SET status = ?2, progress = ?3, stage = ?4, error_message = ?5,
             output_path = COALESCE(?6, output_path), worker_pid = ?7, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id, status, progress, stage, error_message, output_path, worker_pid],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn save_provenance(
    connection: &Connection,
    id: &str,
    provenance: &serde_json::Value,
) -> Result<(), String> {
    let json = serde_json::to_string(provenance).map_err(|error| error.to_string())?;
    connection
        .execute(
            "UPDATE jobs SET result_json = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id, json],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn finish_validation(
    connection: &Connection,
    id: &str,
    report: &ValidationReport,
    output_path: Option<&str>,
) -> Result<(), String> {
    let report_json = serde_json::to_string(report).map_err(|error| error.to_string())?;
    let warning_count = report
        .issues
        .iter()
        .filter(|issue| issue.severity == IssueSeverity::Warning)
        .count();
    let error_count = report
        .issues
        .iter()
        .filter(|issue| issue.severity == IssueSeverity::Error)
        .count();
    let (status, stage, error_message) = if report.can_complete() {
        let stage = if report.status == ValidationStatus::Repaired {
            format!(
                "Completed after {} non-destructive repair(s)",
                report.repairs.len()
            )
        } else if warning_count == 0 {
            "Completed and validated".to_string()
        } else {
            format!("Completed with {warning_count} validation warning(s)")
        };
        ("completed", stage, None)
    } else {
        (
            "validation_failed",
            format!("Validation failed with {error_count} error(s)"),
            Some("The generated beatmap did not pass output validation"),
        )
    };
    connection
        .execute(
            "UPDATE jobs SET status = ?2, progress = 100, stage = ?3, error_message = ?4,
             output_path = ?5, validation_report_json = ?6, worker_pid = NULL,
             updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id, status, stage, error_message, output_path, report_json],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn reset_for_retry(connection: &Connection, id: &str) -> Result<(), String> {
    connection
        .execute(
            "UPDATE jobs SET status = 'queued', progress = 0, stage = 'Waiting for worker', error_message = NULL,
             output_path = NULL, result_json = NULL, validation_report_json = NULL, worker_pid = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            params![id],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn delete_terminal(connection: &Connection, id: &str) -> Result<(), String> {
    let status: Option<String> = connection
        .query_row(
            "SELECT status FROM jobs WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let status = status.ok_or_else(|| "Job was not found".to_string())?;
    if matches!(status.as_str(), "running" | "queued" | "validating") {
        return Err("An active job cannot be deleted".into());
    }
    let changed = connection
        .execute(
            "DELETE FROM jobs WHERE id = ?1 AND status NOT IN ('running', 'queued', 'validating')",
            params![id],
        )
        .map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("Job changed state before it could be deleted".into());
    }
    Ok(())
}

pub fn rollback_queued_insert(connection: &Connection, id: &str) -> Result<(), String> {
    let changed = connection
        .execute(
            "DELETE FROM jobs WHERE id = ?1 AND status = 'queued' AND worker_pid IS NULL",
            params![id],
        )
        .map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("Queued job could not be rolled back safely".into());
    }
    Ok(())
}

pub fn mark_interrupted(connection: &Connection) -> Result<(), String> {
    connection
        .execute(
            "UPDATE jobs SET status = 'interrupted', stage = 'Application closed before the job finished',
             error_message = 'The previous worker session was interrupted', worker_pid = NULL, updated_at = CURRENT_TIMESTAMP
             WHERE status IN ('running', 'queued', 'validating')",
            [],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validation::{
        IssueSeverity, ValidationCode, ValidationIssue,
        types::{VALIDATION_SCHEMA_VERSION, VALIDATOR_VERSION},
    };

    fn version_one_database() -> Connection {
        let connection = Connection::open_in_memory().expect("in-memory database");
        connection
            .execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                 CREATE TABLE jobs (id TEXT PRIMARY KEY, status TEXT NOT NULL, request_json TEXT NOT NULL, result_json TEXT,
                   created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                 INSERT INTO schema_migrations(version) VALUES (1);",
            )
            .expect("version one schema");
        connection
    }

    #[test]
    fn migrates_and_persists_a_job() {
        let connection = version_one_database();
        migrate(&connection).expect("migration succeeds");
        migrate(&connection).expect("migration is idempotent");
        let input = StartJobInput {
            request_schema_version: 1,
            title: "Test Track".into(),
            artist: "Test Artist".into(),
            creator: None,
            title_unicode: None,
            artist_unicode: None,
            source: None,
            tags: vec![],
            audio_file: "C:\\Music\\test.mp3".into(),
            model: crate::packages::STANDARD_MODEL_ID.into(),
            model_version: None,
            model_source: None,
            lora: None,
            lora_version: None,
            lora_source: None,
            difficulty: 4.5,
            difficulties: vec![],
            gamemode: 0,
            seed: 12345,
            descriptors: vec![],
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
        let created = insert(&connection, "BF-TEST", &input).expect("job is inserted");
        assert_eq!(created.status, "queued");
        assert!(created.provenance.is_none());
        assert!(created.validation_report.is_none());
        let provenance = serde_json::json!({
            "schema_version": 1,
            "reproduction_key": "same-input-settings"
        });
        save_provenance(&connection, "BF-TEST", &provenance).unwrap();
        assert_eq!(
            get(&connection, "BF-TEST")
                .unwrap()
                .unwrap()
                .provenance
                .unwrap()["reproduction_key"],
            "same-input-settings"
        );
        assert_eq!(list(&connection).expect("jobs load").len(), 1);
        let comparison = insert_comparison(&connection, "BF-COMPARE", &input, "BF-TEST").unwrap();
        assert_eq!(
            comparison.comparison_source_job_id.as_deref(),
            Some("BF-TEST")
        );
        assert_eq!(
            get_input(&connection, "BF-COMPARE").unwrap().unwrap().seed,
            input.seed
        );
        assert!(
            get(&connection, "BF-TEST")
                .unwrap()
                .unwrap()
                .comparison_source_job_id
                .is_none()
        );
    }

    #[test]
    fn stores_v020_request_for_retry_and_reads_legacy_defaults() {
        let connection = version_one_database();
        migrate(&connection).unwrap();
        let input: StartJobInput = serde_json::from_value(serde_json::json!({
            "requestSchemaVersion": 2,
            "title": "Song", "artist": "Artist", "creator": "Human Mapper",
            "titleUnicode": "原文", "source": "Game", "tags": ["electronic"],
            "audioFile": "song.wav", "model": crate::packages::STANDARD_MODEL_ID,
            "difficulty": 4.8,
            "difficulties": [{
                "id": "normal", "name": "Normal", "difficulty": 4.8, "seed": 7,
                "hpDrainRate": 6, "overallDifficulty": 8.5,
                "sliderMultiplier": 1.6, "sliderTickRate": 2
            }]
        }))
        .unwrap();
        insert(&connection, "BF-V020", &input).unwrap();
        let saved = get_input(&connection, "BF-V020").unwrap().unwrap();
        assert_eq!(saved.model_version, None);
        assert_eq!(saved.creator.as_deref(), Some("Human Mapper"));
        assert_eq!(saved.difficulties[0].slider_multiplier, Some(1.6));
        assert_eq!(saved.difficulties[0].hp_drain_rate, Some(6.0));

        let legacy: StartJobInput = serde_json::from_value(serde_json::json!({
            "title": "Old", "artist": "Artist", "audioFile": "song.wav",
            "model": crate::packages::STANDARD_MODEL_ID, "difficulty": 4.8
        }))
        .unwrap();
        assert_eq!(legacy.request_schema_version, 1);
        assert!(legacy.creator.is_none());
        assert!(legacy.tags.is_empty());

        let legacy_json = serde_json::json!({
            "title": "Old", "artist": "Artist", "audioFile": "song.wav",
            "model": crate::packages::STANDARD_MODEL_ID, "difficulty": 4.8
        })
        .to_string();
        connection
            .execute(
                "INSERT INTO jobs(id, status, request_json) VALUES (?1, 'interrupted', ?2)",
                params!["BF-OLD", legacy_json],
            )
            .unwrap();
        reset_for_retry(&connection, "BF-OLD").unwrap();
        let restored = get_input(&connection, "BF-OLD").unwrap().unwrap();
        assert_eq!(restored.request_schema_version, 1);
        assert_eq!(
            get(&connection, "BF-OLD")
                .unwrap()
                .unwrap()
                .model_version
                .as_deref(),
            Some(crate::packages::LEGACY_V32_VERSION)
        );
        assert_eq!(restored.title, "Old");
        assert!(restored.creator.is_none());
        assert!(restored.tags.is_empty());

        let mut selected = saved;
        selected.model = "mapperatorinator-v30-standard".into();
        selected.model_version = Some("30.a4c6e6e6".into());
        selected.model_source = Some("https://huggingface.co/OliBomby/Mapperatorinator-v30/tree/a4c6e6e69c055711c2293d63161c0e52980e56a1".into());
        insert(&connection, "BF-V030", &selected).unwrap();
        let stored = get_input(&connection, "BF-V030").unwrap().unwrap();
        assert_eq!(stored.model, selected.model);
        assert_eq!(stored.model_version, selected.model_version);
        assert_eq!(stored.model_source, selected.model_source);
        let record = get(&connection, "BF-V030").unwrap().unwrap();
        assert_eq!(record.model_version, selected.model_version);
        assert_eq!(record.model_source, selected.model_source);
    }

    #[test]
    fn repairs_validation_column_when_shared_version_three_is_already_marked() {
        let connection = version_one_database();
        connection
            .execute_batch(
                "INSERT INTO schema_migrations(version) VALUES (3);
                 INSERT INTO schema_migrations(version) VALUES (4);",
            )
            .expect("package migration markers");

        migrate(&connection).expect("jobs schema is repaired");
        migrate(&connection).expect("repair is idempotent");

        assert!(has_column(&connection, "jobs", "validation_report_json").unwrap());
    }

    #[test]
    fn marks_active_jobs_interrupted() {
        let connection = version_one_database();
        migrate(&connection).expect("migration succeeds");
        let input = StartJobInput {
            request_schema_version: 1,
            title: "Test".into(),
            artist: "Artist".into(),
            creator: None,
            title_unicode: None,
            artist_unicode: None,
            source: None,
            tags: vec![],
            audio_file: "test.wav".into(),
            model: crate::packages::STANDARD_MODEL_ID.into(),
            model_version: None,
            model_source: None,
            lora: None,
            lora_version: None,
            lora_source: None,
            difficulty: 3.0,
            difficulties: vec![],
            gamemode: 0,
            seed: 12345,
            descriptors: vec![],
            negative_descriptors: vec![],
            reference_beatmap: None,
            background_image: None,
            video_file: None,
            video_start_time_ms: 0,
            approach_rate: Some(9.0),
            circle_size: Some(4.0),
            hitsounded: true,
            scenario: "hang".into(),
        };
        insert(&connection, "BF-TEST", &input).expect("job is inserted");
        assert_eq!(active_ids(&connection).unwrap(), vec!["BF-TEST"]);
        connection
            .execute(
                "UPDATE jobs SET status = 'validating' WHERE id = 'BF-TEST'",
                [],
            )
            .unwrap();
        assert_eq!(active_ids(&connection).unwrap(), vec!["BF-TEST"]);
        mark_interrupted(&connection).expect("recovery succeeds");
        assert!(active_ids(&connection).unwrap().is_empty());
        assert_eq!(
            get(&connection, "BF-TEST").unwrap().unwrap().status,
            "interrupted"
        );
    }

    #[test]
    fn validation_result_is_persisted_with_the_terminal_state() {
        let connection = version_one_database();
        migrate(&connection).expect("migration succeeds");
        let input = StartJobInput {
            request_schema_version: 1,
            title: "Test".into(),
            artist: "Artist".into(),
            creator: None,
            title_unicode: None,
            artist_unicode: None,
            source: None,
            tags: vec![],
            audio_file: "test.wav".into(),
            model: crate::packages::STANDARD_MODEL_ID.into(),
            model_version: None,
            model_source: None,
            lora: None,
            lora_version: None,
            lora_source: None,
            difficulty: 3.0,
            difficulties: vec![],
            gamemode: 0,
            seed: 12345,
            descriptors: vec![],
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
        insert(&connection, "BF-VALIDATED", &input).unwrap();
        let report = ValidationReport {
            schema_version: VALIDATION_SCHEMA_VERSION,
            validator_version: VALIDATOR_VERSION.into(),
            job_id: "BF-VALIDATED".into(),
            status: ValidationStatus::ValidWithWarnings,
            source_path: "raw/result.osz".into(),
            validated_path: Some("validated/result.osz".into()),
            issues: vec![ValidationIssue {
                code: ValidationCode::MetadataIncomplete,
                severity: IssueSeverity::Warning,
                section: Some("Metadata".into()),
                line: None,
                message: "Metadata is incomplete".into(),
                repairable: true,
            }],
            statistics: None,
            time_analysis: vec![],
            repairs: Vec::new(),
            started_at: "2026-10-07T00:00:00Z".into(),
            completed_at: "2026-10-07T00:00:01Z".into(),
        };

        finish_validation(
            &connection,
            "BF-VALIDATED",
            &report,
            Some("C:\\jobs\\BF-VALIDATED\\validated\\result.osz"),
        )
        .unwrap();

        let persisted = get(&connection, "BF-VALIDATED").unwrap().unwrap();
        assert_eq!(persisted.status, "completed");
        assert_eq!(persisted.validation_report, Some(report));
        assert!(!persisted.output_available);
        assert!(persisted.output_path.unwrap().contains("validated"));
    }

    #[test]
    fn completed_job_reports_when_its_output_is_removed() {
        let connection = version_one_database();
        migrate(&connection).unwrap();
        let input = StartJobInput {
            request_schema_version: 1,
            title: "Artifact state".into(),
            artist: "Artist".into(),
            creator: None,
            title_unicode: None,
            artist_unicode: None,
            source: None,
            tags: vec![],
            audio_file: "test.wav".into(),
            model: crate::packages::STANDARD_MODEL_ID.into(),
            model_version: None,
            model_source: None,
            lora: None,
            lora_version: None,
            lora_source: None,
            difficulty: 4.0,
            difficulties: vec![],
            gamemode: 0,
            seed: 7,
            descriptors: vec![],
            negative_descriptors: vec![],
            reference_beatmap: None,
            background_image: None,
            video_file: None,
            video_start_time_ms: 0,
            approach_rate: None,
            circle_size: None,
            hitsounded: true,
            scenario: "success".into(),
        };
        insert(&connection, "BF-ARTIFACT", &input).unwrap();

        let unique = format!(
            "beatforge-job-artifact-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let directory = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&directory).unwrap();
        let artifact = directory.join("result.osz");
        std::fs::write(&artifact, b"fixture").unwrap();
        update_state(
            &connection,
            "BF-ARTIFACT",
            "completed",
            100,
            "Completed",
            None,
            artifact.to_str(),
            None,
        )
        .unwrap();

        assert!(
            get(&connection, "BF-ARTIFACT")
                .unwrap()
                .unwrap()
                .output_available
        );
        std::fs::remove_file(&artifact).unwrap();
        let restored = get(&connection, "BF-ARTIFACT").unwrap().unwrap();
        assert_eq!(restored.status, "completed");
        assert!(!restored.output_available);
        assert_eq!(restored.output_path.as_deref(), artifact.to_str());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn regeneration_preserves_the_source_and_terminal_delete_is_explicit() {
        let connection = version_one_database();
        migrate(&connection).expect("migration succeeds");
        let input = StartJobInput {
            request_schema_version: 1,
            title: "Source Track".into(),
            artist: "Source Artist".into(),
            creator: None,
            title_unicode: None,
            artist_unicode: None,
            source: None,
            tags: vec![],
            audio_file: "C:\\Music\\source.flac".into(),
            model: crate::packages::STANDARD_MODEL_ID.into(),
            model_version: None,
            model_source: None,
            lora: None,
            lora_version: None,
            lora_source: None,
            difficulty: 5.5,
            difficulties: vec![],
            gamemode: 0,
            seed: 321,
            descriptors: vec!["streams".into()],
            negative_descriptors: vec![],
            reference_beatmap: Some("C:\\Maps\\reference.osu".into()),
            background_image: None,
            video_file: None,
            video_start_time_ms: 0,
            approach_rate: Some(9.2),
            circle_size: Some(4.0),
            hitsounded: true,
            scenario: "success".into(),
        };
        insert(&connection, "BF-SOURCE", &input).unwrap();
        assert!(delete_terminal(&connection, "BF-SOURCE").is_err());
        update_state(
            &connection,
            "BF-SOURCE",
            "completed",
            100,
            "Completed",
            None,
            None,
            None,
        )
        .unwrap();

        let copied_input = get_input(&connection, "BF-SOURCE").unwrap().unwrap();
        insert(&connection, "BF-REGENERATED", &copied_input).unwrap();
        assert!(get(&connection, "BF-SOURCE").unwrap().is_some());
        assert_eq!(
            get_input(&connection, "BF-REGENERATED")
                .unwrap()
                .unwrap()
                .reference_beatmap
                .as_deref(),
            Some("C:\\Maps\\reference.osu")
        );

        insert(&connection, "BF-ROLLBACK", &copied_input).unwrap();
        rollback_queued_insert(&connection, "BF-ROLLBACK").unwrap();
        assert!(get(&connection, "BF-ROLLBACK").unwrap().is_none());

        delete_terminal(&connection, "BF-SOURCE").unwrap();
        assert!(get(&connection, "BF-SOURCE").unwrap().is_none());
        assert!(get(&connection, "BF-REGENERATED").unwrap().is_some());
        assert!(delete_terminal(&connection, "BF-MISSING").is_err());
    }
}
