mod support;

use std::cell::RefCell;
use std::rc::Rc;

use nix_core::judgment::{
    evaluate_idea, AssessmentConclusion, EvidenceItem, EvidenceKind, JudgeContext, JudgeExecutor,
    JudgmentGroups, JudgmentIdea, JudgmentInput, JudgmentOptions, NeutralVoteValue,
};
use serde_json::{json, Value};

type Handler = Box<dyn Fn(&JudgeContext) -> nix_core::error::Result<Value>>;

struct FnJudge {
    id: String,
    model: Option<String>,
    handler: Handler,
}

impl JudgeExecutor for FnJudge {
    fn id(&self) -> &str {
        &self.id
    }
    fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
    fn execute(&self, context: &JudgeContext) -> nix_core::error::Result<Value> {
        (self.handler)(context)
    }
}

fn judge<F>(id: &str, model: Option<&str>, f: F) -> FnJudge
where
    F: Fn(&JudgeContext) -> nix_core::error::Result<Value> + 'static,
{
    FnJudge {
        id: id.to_string(),
        model: model.map(str::to_string),
        handler: Box::new(f),
    }
}

fn assessment(context: &JudgeContext, confidence: f64, arguments: &[&str]) -> Value {
    json!({
        "judgeId": context.judge_id,
        "role": context.role.as_str(),
        "conclusion": "strong",
        "confidence": confidence,
        "arguments": arguments,
        "evidenceRefs": ["e1"],
        "assumptions": [],
        "unknowns": []
    })
}

fn vote(
    context: &JudgeContext,
    vote: &str,
    confidence: f64,
    rationale: &str,
    evidence: &[&str],
) -> Value {
    json!({
        "judgeId": context.judge_id,
        "vote": vote,
        "confidence": confidence,
        "rationale": rationale,
        "evidenceRefs": evidence,
        "conditions": [],
        "risks": []
    })
}

fn input() -> JudgmentInput {
    JudgmentInput {
        idea: JudgmentIdea {
            title: "Add offline mode".to_string(),
            statement: "Let users queue work while disconnected.".to_string(),
            constraints: Some(vec!["Ship in one sprint".to_string()]),
        },
        evidence: vec![
            EvidenceItem {
                id: "e2".to_string(),
                claim: "Users report flaky connections".to_string(),
                source: "support tickets".to_string(),
                kind: EvidenceKind::Observation,
                retrieved_at: None,
            },
            EvidenceItem {
                id: "e1".to_string(),
                claim: "Sync engine exists".to_string(),
                source: "architecture doc".to_string(),
                kind: EvidenceKind::Fact,
                retrieved_at: None,
            },
        ],
    }
}

#[test]
fn pro_and_con_groups_are_isolated_and_neutral_votes_synthesize_adopt() {
    let seen: Rc<RefCell<Vec<(String, String, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let record = seen.clone();
    let pro = judge("pro-1", None, move |context| {
        record.borrow_mut().push((
            context.judge_id.clone(),
            context.instructions.clone(),
            context.evidence.iter().any(|item| item.id == "e1"),
        ));
        Ok(assessment(context, 0.9, &["faster offline work"]))
    });
    let seen_con = seen.clone();
    let con = judge("con-1", None, move |context| {
        seen_con.borrow_mut().push((
            context.judge_id.clone(),
            context.instructions.clone(),
            context.evidence.iter().any(|item| item.id == "e2"),
        ));
        Ok(assessment(context, 0.8, &["sync conflicts"]))
    });
    let neutral_handlers: [(&str, &str, f64, &str, Vec<&str>); 5] = [
        ("n1", "adopt", 0.9, "good evidence", vec!["e1"]),
        ("n2", "adopt", 0.8, "clear win", vec!["e1", "e2"]),
        ("n3", "adopt", 0.7, "worth it", vec!["e1"]),
        ("n4", "reject", 0.5, "too risky", vec!["e2"]),
        ("n5", "reject", 0.5, "unclear scope", vec!["e2"]),
    ];
    let neutral: Vec<FnJudge> = neutral_handlers
        .iter()
        .map(|(id, choice, confidence, rationale, refs)| {
            let id = id.to_string();
            let choice = choice.to_string();
            let confidence = *confidence;
            let rationale = rationale.to_string();
            let refs: Vec<String> = refs.iter().map(|value| value.to_string()).collect();
            judge(&id, Some("model-a"), move |context| {
                let ref_values: Vec<&str> = refs.iter().map(String::as_str).collect();
                Ok(vote(context, &choice, confidence, &rationale, &ref_values))
            })
        })
        .collect();
    let neutral_refs: Vec<&dyn JudgeExecutor> = neutral
        .iter()
        .map(|item| item as &dyn JudgeExecutor)
        .collect();
    let groups = JudgmentGroups {
        pro: vec![&pro],
        con: vec![&con],
        neutral: neutral_refs,
    };
    let result = evaluate_idea(
        &input(),
        &groups,
        &JudgmentOptions {
            minimum_quorum: None,
            now: Some("2026-01-01T00:00:00.000Z".to_string()),
        },
    )
    .unwrap();

    let seen = seen.borrow();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].0, "pro-1");
    assert!(seen[0]
        .1
        .contains("Argue the strongest evidence-grounded case in favor"));
    assert!(seen[0].2);
    assert_eq!(seen[1].0, "con-1");
    assert!(seen[1]
        .1
        .contains("Argue the strongest evidence-grounded case against"));
    assert!(seen[1].2);
    assert!(result.audit.isolation.pro_contexts == 1);
    assert_eq!(result.audit.isolation.con_contexts, 1);
    assert_eq!(result.audit.isolation.neutral_contexts, 5);
    assert!(!result.audit.isolation.cross_group_exposure);
    assert!(!result.audit.isolation.neutral_saw_arguments);
    assert_eq!(result.status, "complete");
    assert_eq!(result.evaluated_at, "2026-01-01T00:00:00.000Z");
    assert_eq!(result.schema_version, 1);
    assert_eq!(result.pro[0].conclusion, AssessmentConclusion::Strong);
    assert_eq!(result.pro[0].evidence_refs, vec!["e1"]);
    assert_eq!(result.votes.len(), 5);
    assert_eq!(result.synthesis.verdict, NeutralVoteValue::Adopt);
    assert_eq!(result.synthesis.agreement, 0.6);
    assert_eq!(result.synthesis.confidence, 0.38);
    assert_eq!(result.synthesis.quorum.valid, 5);
    assert_eq!(result.synthesis.quorum.required, 3);
    assert_eq!(result.synthesis.quorum.total, 5);
    assert_eq!(result.synthesis.disagreement.len(), 2);
    assert_eq!(result.synthesis.strongest_pro, vec!["faster offline work"]);
    assert_eq!(result.synthesis.strongest_con, vec!["sync conflicts"]);
    assert_eq!(result.synthesis.evidence_refs, vec!["e1", "e2"]);
    assert!(result
        .synthesis
        .uncertainty
        .iter()
        .any(|item| item.contains("correlated reasoning risk")));
    assert!(result
        .audit
        .correlated_risks
        .contains(&"shared-model".to_string()));
    assert_eq!(result.audit.models.get("model-a"), Some(&5));
    assert!(result.synthesis.limitations.len() >= 2);
}

#[test]
fn tie_produces_defer_and_states_no_majority() {
    let pro = judge("pro-1", None, |context| {
        Ok(assessment(context, 0.9, &["pro"]))
    });
    let con = judge("con-1", None, |context| {
        Ok(assessment(context, 0.9, &["con"]))
    });
    let choices = ["adopt", "adopt", "reject", "reject", "defer"];
    let neutral: Vec<FnJudge> = choices
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let choice = *choice;
            judge(&format!("n{index}"), None, move |context| {
                Ok(vote(
                    context,
                    choice,
                    0.8,
                    &format!("rationale {index}"),
                    &["e1"],
                ))
            })
        })
        .collect();
    let neutral_refs: Vec<&dyn JudgeExecutor> = neutral
        .iter()
        .map(|item| item as &dyn JudgeExecutor)
        .collect();
    let groups = JudgmentGroups {
        pro: vec![&pro],
        con: vec![&con],
        neutral: neutral_refs,
    };
    let result = evaluate_idea(&input(), &groups, &JudgmentOptions::default()).unwrap();
    assert_eq!(result.synthesis.verdict, NeutralVoteValue::Defer);
    assert_eq!(result.synthesis.agreement, 0.2);
    assert_eq!(result.synthesis.confidence, 0.13);
    assert!(result
        .synthesis
        .uncertainty
        .iter()
        .any(|item| item == "no majority: adopt 2, reject 2, defer 1"));
    assert_eq!(result.synthesis.disagreement.len(), 4);
}

#[test]
fn missing_and_invalid_votes_are_audited_and_force_partial_or_defer() {
    let pro = judge("pro-1", None, |_| {
        Err(nix_core::error::NixError::new("executor crashed"))
    });
    let con = judge("con-1", None, |context| {
        Ok(assessment(context, 0.9, &["con"]))
    });
    let neutral: Vec<FnJudge> = (0..5)
        .map(|index| match index {
            0 => judge("n0", None, |context| Ok(vote(context, "adopt", 0.9, "ok", &["e1"]))),
            1 => judge("n1", None, |context| Ok(vote(context, "adopt", 0.9, "ok", &["e1"]))),
            2 => judge("n2", None, |_| Ok(Value::Null)),
            3 => judge("n3", None, |_context| {
                Ok(json!({"judgeId": "wrong", "vote": "adopt", "confidence": 0.9, "rationale": "x", "evidenceRefs": ["e1"], "conditions": [], "risks": []}))
            }),
            4 => judge("n4", None, |context| {
                let mut value = vote(context, "adopt", 0.9, "ok", &["e1"]);
                value["evidenceRefs"] = json!(["unknown"]);
                Ok(value)
            }),
            _ => judge("n-other", None, |context| Ok(vote(context, "adopt", 0.9, "ok", &["e1"]))),
        })
        .collect();
    let neutral_refs: Vec<&dyn JudgeExecutor> = neutral
        .iter()
        .map(|item| item as &dyn JudgeExecutor)
        .collect();
    let groups = JudgmentGroups {
        pro: vec![&pro],
        con: vec![&con],
        neutral: neutral_refs,
    };
    let result = evaluate_idea(
        &input(),
        &groups,
        &JudgmentOptions {
            minimum_quorum: Some(4),
            now: None,
        },
    )
    .unwrap();
    assert_eq!(result.status, "partial");
    assert_eq!(result.audit.missing.len(), 2);
    assert!(result
        .audit
        .missing
        .iter()
        .any(|issue| issue.judge_id == "pro-1" && issue.reason == "executor crashed"));
    assert!(result
        .audit
        .missing
        .iter()
        .any(|issue| issue.judge_id == "neutral-3" && issue.reason == "executor returned no vote"));
    assert_eq!(result.audit.invalid.len(), 2);
    assert!(result
        .audit
        .invalid
        .iter()
        .any(|issue| issue.judge_id == "neutral-4"
            && issue.reason == "judgeId does not match the assigned judge"));
    assert!(result.audit.invalid.iter().any(
        |issue| issue.judge_id == "neutral-5" && issue.reason == "unknown evidence id: unknown"
    ));
    assert_eq!(result.synthesis.verdict, NeutralVoteValue::Defer);
    assert_eq!(result.synthesis.quorum.valid, 2);
    assert_eq!(result.synthesis.confidence, 0.0);
    assert!(result
        .synthesis
        .uncertainty
        .iter()
        .any(|item| item.contains("insufficient quorum")));
    assert!(result
        .synthesis
        .uncertainty
        .iter()
        .any(|item| item == "partial evaluation: 2 missing, 2 invalid"));
}

#[test]
fn validate_input_and_groups_errors() {
    let pro = judge("pro-1", None, |context| {
        Ok(assessment(context, 0.9, &["pro"]))
    });
    let con = judge("con-1", None, |context| {
        Ok(assessment(context, 0.9, &["con"]))
    });
    let neutral: Vec<FnJudge> = (0..5)
        .map(|index| {
            judge(&format!("n{index}"), None, |context| {
                Ok(vote(context, "adopt", 0.9, "ok", &["e1"]))
            })
        })
        .collect();
    let neutral_refs: Vec<&dyn JudgeExecutor> = neutral
        .iter()
        .map(|item| item as &dyn JudgeExecutor)
        .collect();
    let groups = JudgmentGroups {
        pro: vec![&pro],
        con: vec![&con],
        neutral: neutral_refs,
    };

    let mut bad_input = input();
    bad_input.idea.title = "  ".to_string();
    assert!(evaluate_idea(&bad_input, &groups, &JudgmentOptions::default()).is_err());
    let mut bad_input = input();
    bad_input.evidence.clear();
    assert!(evaluate_idea(&bad_input, &groups, &JudgmentOptions::default()).is_err());
    let mut bad_input = input();
    bad_input.evidence[1].id = "e2".to_string();
    let error = evaluate_idea(&bad_input, &groups, &JudgmentOptions::default()).unwrap_err();
    assert!(error.to_string().contains("Evidence ids must be unique"));

    let missing_pro = JudgmentGroups {
        pro: vec![],
        con: vec![&con],
        neutral: vec![&neutral[0] as &dyn JudgeExecutor; 5],
    };
    assert!(evaluate_idea(&input(), &missing_pro, &JudgmentOptions::default()).is_err());
    let dup_groups = JudgmentGroups {
        pro: vec![&pro, &pro],
        con: vec![&con],
        neutral: groups.neutral.clone(),
    };
    assert!(evaluate_idea(&input(), &dup_groups, &JudgmentOptions::default()).is_err());
    let four_neutral: Vec<FnJudge> = (0..4)
        .map(|index| {
            judge(&format!("x{index}"), None, |context| {
                Ok(vote(context, "adopt", 0.9, "ok", &["e1"]))
            })
        })
        .collect();
    let four_refs: Vec<&dyn JudgeExecutor> = four_neutral
        .iter()
        .map(|item| item as &dyn JudgeExecutor)
        .collect();
    let wrong_count = JudgmentGroups {
        pro: vec![&pro],
        con: vec![&con],
        neutral: four_refs,
    };
    assert!(evaluate_idea(&input(), &wrong_count, &JudgmentOptions::default()).is_err());
    assert!(evaluate_idea(
        &input(),
        &groups,
        &JudgmentOptions {
            minimum_quorum: Some(6),
            now: None
        }
    )
    .is_err());

    let invalid_assessment = judge("pro-bad", None, |context| {
        Ok(json!({
            "judgeId": context.judge_id,
            "role": context.role.as_str(),
            "conclusion": "invalid",
            "confidence": 2.0,
            "arguments": [],
            "evidenceRefs": [],
            "assumptions": [],
            "unknowns": []
        }))
    });
    let bad_groups = JudgmentGroups {
        pro: vec![&invalid_assessment],
        con: vec![&con],
        neutral: groups.neutral.clone(),
    };
    let result = evaluate_idea(&input(), &bad_groups, &JudgmentOptions::default()).unwrap();
    assert_eq!(result.audit.invalid.len(), 1);
    assert!(result.audit.invalid[0].reason.contains("conclusion"));
}

#[test]
fn correlated_risks_include_single_evidence_dependence() {
    let pro = judge("pro-1", None, |context| {
        Ok(assessment(context, 0.9, &["pro"]))
    });
    let con = judge("con-1", None, |context| {
        Ok(assessment(context, 0.9, &["con"]))
    });
    let neutral: Vec<FnJudge> = (0..5)
        .map(|index| {
            judge(
                &format!("n{index}"),
                Some(&format!("model-{index}")),
                move |context| {
                    Ok(vote(
                        context,
                        "adopt",
                        0.9,
                        &format!("distinct reasoning {index}"),
                        &["e1"],
                    ))
                },
            )
        })
        .collect();
    let neutral_refs: Vec<&dyn JudgeExecutor> = neutral
        .iter()
        .map(|item| item as &dyn JudgeExecutor)
        .collect();
    let groups = JudgmentGroups {
        pro: vec![&pro],
        con: vec![&con],
        neutral: neutral_refs,
    };
    let result = evaluate_idea(&input(), &groups, &JudgmentOptions::default()).unwrap();
    assert_eq!(
        result.audit.correlated_risks,
        vec!["single-evidence-dependence".to_string()]
    );
    assert_eq!(result.synthesis.confidence, 0.72);
}
