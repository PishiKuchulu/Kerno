//! Hybrid Intelligence Router, Multi-Step Action Planner & Contract Validator for FARMAN.

pub mod planner;
pub mod router;
pub mod validation;

pub use planner::DefaultActionPlanner;
pub use router::{IntelligenceRouter, RoutingThresholds, route_intelligence};
pub use validation::{validate_action_plan, validate_action_plan_schema};

#[cfg(test)]
mod tests {
    use super::*;
    use command_core::ports::ActionPlanner;
    use command_core::{
        ConfidenceScore, DetectedLanguage, EntityKind, EntitySource, EntityValue, ExtractedEntity,
        IntelligenceLayer, Intent, IntentAssessment, IntentCategory, IntentConfidence,
        IntentFamily, IntentId, LanguageCode, NormalizedRequest, PlanStatus, RequestId,
        ScriptProfile, TextDirection, TypedAction,
    };

    fn make_req(text: &str) -> NormalizedRequest {
        NormalizedRequest {
            request_id: RequestId::new(),
            original_text: text.to_owned(),
            normalized_text: text.to_owned(),
            detected_language: DetectedLanguage {
                primary: LanguageCode::English,
                script_profile: ScriptProfile::Latin,
                confidence: ConfidenceScore::clamped(0.99),
                contains_persian: false,
                contains_latin: true,
                direction: TextDirection::Ltr,
            },
            tokens: text.split_whitespace().map(str::to_owned).collect(),
            rich_tokens: Vec::new(),
            protected_literals: Vec::new(),
            transformations_applied: Vec::new(),
        }
    }

    #[test]
    fn generates_schema_valid_single_step_and_multi_step_dependency_plans()
    -> Result<(), Box<dyn std::error::Error>> {
        let planner = DefaultActionPlanner::new();

        // 1. Single-step system.info
        let req1 = make_req("show system info");
        let assess1 = IntentAssessment {
            intent: Intent {
                id: IntentId::new("system.info")?,
                family: IntentFamily::GetSystemInformation,
                category: IntentCategory::SystemInfo,
                source_layer: IntelligenceLayer::FastNlp,
                summary_key: "intent.system.info".to_owned(),
                matched_pattern: None,
            },
            entities: Vec::new(),
            confidence: IntentConfidence::new(
                ConfidenceScore::new(0.95)?,
                IntelligenceLayer::FastNlp,
                None,
                "unit test",
            ),
            ambiguous: false,
            missing_required_entities: Vec::new(),
            alternative_candidates: Vec::new(),
        };
        let plan1 = planner.build_plan(&req1, assess1)?;
        assert_eq!(plan1.steps.len(), 1);
        assert!(validate_action_plan(&plan1).is_valid);

        // 2. Multi-step: Find all PDF files in Downloads and sort by size
        let req2 = make_req("Find all PDF files in my Downloads folder and sort them by size.");
        let assess2 = IntentAssessment {
            intent: Intent {
                id: IntentId::new("file.search")?,
                family: IntentFamily::SearchFiles,
                category: IntentCategory::FileSystem,
                source_layer: IntelligenceLayer::FastNlp,
                summary_key: "intent.file.search".to_owned(),
                matched_pattern: Some("find all".to_owned()),
            },
            entities: vec![
                ExtractedEntity {
                    kind: EntityKind::DirectoryPath,
                    raw_span: None,
                    raw_value: "Downloads".to_owned(),
                    normalized_value: "known:downloads".to_owned(),
                    typed_value: Some(EntityValue::Text("known:downloads".to_owned())),
                    confidence: ConfidenceScore::clamped(0.95),
                    source: EntitySource::SynonymMap,
                },
                ExtractedEntity {
                    kind: EntityKind::FileExtension,
                    raw_span: None,
                    raw_value: "PDF".to_owned(),
                    normalized_value: "pdf".to_owned(),
                    typed_value: Some(EntityValue::Extension("pdf".to_owned())),
                    confidence: ConfidenceScore::clamped(0.95),
                    source: EntitySource::SynonymMap,
                },
                ExtractedEntity {
                    kind: EntityKind::SortField,
                    raw_span: None,
                    raw_value: "size".to_owned(),
                    normalized_value: "size".to_owned(),
                    typed_value: Some(EntityValue::Text("size".to_owned())),
                    confidence: ConfidenceScore::clamped(0.95),
                    source: EntitySource::SynonymMap,
                },
                ExtractedEntity {
                    kind: EntityKind::SortDirection,
                    raw_span: None,
                    raw_value: "descending".to_owned(),
                    normalized_value: "descending".to_owned(),
                    typed_value: Some(EntityValue::Text("descending".to_owned())),
                    confidence: ConfidenceScore::clamped(0.90),
                    source: EntitySource::DeterministicRule,
                },
            ],
            confidence: IntentConfidence::new(
                ConfidenceScore::new(0.94)?,
                IntelligenceLayer::FastNlp,
                None,
                "multi-step test",
            ),
            ambiguous: false,
            missing_required_entities: Vec::new(),
            alternative_candidates: Vec::new(),
        };

        let plan2 = planner.build_plan(&req2, assess2)?;
        assert_eq!(plan2.status, PlanStatus::Interpreted);
        assert_eq!(plan2.steps.len(), 5);
        assert!(matches!(
            plan2.steps[0].action,
            TypedAction::ResolveKnownDirectory { .. }
        ));
        assert!(matches!(
            plan2.steps[1].action,
            TypedAction::SearchFiles { .. }
        ));
        assert_eq!(plan2.steps[1].depends_on, vec![plan2.steps[0].step_id]);
        assert!(matches!(
            plan2.steps[2].action,
            TypedAction::CollectFileMetadata { .. }
        ));
        assert_eq!(plan2.steps[2].depends_on, vec![plan2.steps[1].step_id]);
        assert!(matches!(
            plan2.steps[3].action,
            TypedAction::SortResults { .. }
        ));
        assert_eq!(plan2.steps[3].depends_on, vec![plan2.steps[2].step_id]);
        assert!(matches!(
            plan2.steps[4].action,
            TypedAction::PresentResults { .. }
        ));
        assert_eq!(plan2.steps[4].depends_on, vec![plan2.steps[3].step_id]);

        let val = validate_action_plan(&plan2);
        assert!(val.is_valid, "validation issues: {:?}", val.issues);
        Ok(())
    }
}
