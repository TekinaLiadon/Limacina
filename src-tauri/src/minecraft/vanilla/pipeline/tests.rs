use super::run_vanilla_phases;
use crate::minecraft::vanilla::download::VanillaPhaseInfo;
use crate::minecraft::vanilla::structs::AssetIndexContent;
use crate::test_support::version_manifest;
use crate::utils::integrity::IntegrityTarget;
use anyhow::Result;
use async_trait::async_trait;
use serde_json::json;
use std::path::PathBuf;

struct RecordingExecutor {
    index: Option<AssetIndexContent>,
    events: Vec<String>,
    asset_paths: Vec<PathBuf>,
}

#[async_trait]
impl super::VanillaPhaseExecutor for RecordingExecutor {
    async fn fetch(
        &mut self,
        phase: &'static VanillaPhaseInfo,
        targets: Vec<IntegrityTarget>,
    ) -> Result<()> {
        self.events.push(format!("fetch:{}", phase.id));
        if phase.id == "mc.assets" {
            self.asset_paths = targets.into_iter().map(|t| t.rel_path).collect();
        }
        Ok(())
    }

    async fn natives(
        &mut self,
        mc_version: &str,
        natives_rel: Vec<(PathBuf, Option<Vec<String>>)>,
    ) -> Result<()> {
        self.events
            .push(format!("natives:{mc_version}:{}", natives_rel.len()));
        Ok(())
    }

    async fn asset_index(&mut self, _target: IntegrityTarget) -> Result<AssetIndexContent> {
        self.events.push("asset_index".to_string());
        self.index
            .take()
            .ok_or_else(|| anyhow::anyhow!("индекс ресурсов недоступен"))
    }
}

fn asset_index() -> AssetIndexContent {
    serde_json::from_value(json!({
        "objects": {
            "a.png": { "hash": "abcdef1234567890abcdef1234567890abcdef12", "size": 1 },
            "b.png": { "hash": "1234567890abcdef1234567890abcdef12345678", "size": 1 }
        }
    }))
    .unwrap()
}

#[tokio::test]
async fn phases_run_in_order_and_feed_asset_targets() {
    let mut exec = RecordingExecutor {
        index: Some(asset_index()),
        events: Vec::new(),
        asset_paths: Vec::new(),
    };

    run_vanilla_phases(&mut exec, &version_manifest(json!([])))
        .await
        .expect("конвейер фаз");

    assert_eq!(
        exec.events,
        vec![
            "fetch:mc.jar".to_string(),
            "fetch:mc.libs".to_string(),
            "natives:1.18.2:0".to_string(),
            "asset_index".to_string(),
            "fetch:mc.assets".to_string(),
        ]
    );
    exec.asset_paths.sort();
    assert_eq!(
        exec.asset_paths,
        vec![
            PathBuf::from("assets/objects/12/1234567890abcdef1234567890abcdef12345678"),
            PathBuf::from("assets/objects/ab/abcdef1234567890abcdef1234567890abcdef12"),
        ]
    );
}

#[tokio::test]
async fn asset_index_failure_aborts_before_assets() {
    let mut exec = RecordingExecutor {
        index: None,
        events: Vec::new(),
        asset_paths: Vec::new(),
    };

    let result = run_vanilla_phases(&mut exec, &version_manifest(json!([]))).await;

    assert!(result.is_err(), "сбой индекса должен прервать конвейер");
    assert_eq!(
        exec.events,
        vec![
            "fetch:mc.jar".to_string(),
            "fetch:mc.libs".to_string(),
            "natives:1.18.2:0".to_string(),
            "asset_index".to_string(),
        ]
    );
}
