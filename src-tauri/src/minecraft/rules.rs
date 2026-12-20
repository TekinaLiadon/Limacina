use crate::minecraft::vanilla::structs::Rule;
use crate::utils::env_info::{get_arch_label, get_current_os};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone)]
pub struct RuleCore {
    pub action: RuleAction,
    pub os: Option<String>,
    pub arch: Option<String>,
    pub features: Option<HashMap<String, bool>>,
}

impl RuleCore {
    fn matches_os(&self) -> bool {
        let name_ok = self
            .os
            .as_deref()
            .is_none_or(|name| name == get_current_os());
        let arch_ok = self
            .arch
            .as_deref()
            .is_none_or(|arch| arch == get_arch_label());
        name_ok && arch_ok
    }

    fn has_features(&self) -> bool {
        self.features.is_some()
    }
}

fn evaluate(rules: &[RuleCore]) -> bool {
    let mut allowed = false;
    for rule in rules {
        if rule.matches_os() && !rule.has_features() {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

pub fn is_core_rules_allowed(rules: Option<&[RuleCore]>) -> bool {
    rules.is_none_or(evaluate)
}

pub fn is_typed_rule_allowed(rules: Option<&[Rule]>) -> bool {
    let cores: Option<Vec<RuleCore>> = rules.map(|rules| rules.iter().map(rule_to_core).collect());
    is_core_rules_allowed(cores.as_deref())
}

fn rule_to_core(rule: &Rule) -> RuleCore {
    RuleCore {
        action: match rule.action.as_str() {
            "allow" => RuleAction::Allow,
            _ => RuleAction::Disallow,
        },
        os: rule.os.as_ref().and_then(|os| os.name.clone()),
        arch: rule.os.as_ref().and_then(|os| os.arch.clone()),
        features: rule.features.clone(),
    }
}

pub fn is_json_rules_allowed(rules: &[Value]) -> bool {
    let cores: Vec<RuleCore> = rules.iter().map(json_rule_to_core).collect();
    evaluate(&cores)
}

fn json_rule_to_core(rule: &Value) -> RuleCore {
    RuleCore {
        action: match rule.get("action").and_then(|a| a.as_str()) {
            Some("allow") => RuleAction::Allow,
            _ => RuleAction::Disallow,
        },
        os: rule
            .get("os")
            .and_then(|os| os.get("name"))
            .and_then(|n| n.as_str())
            .map(String::from),
        arch: rule
            .get("os")
            .and_then(|os| os.get("arch"))
            .and_then(|a| a.as_str())
            .map(String::from),
        features: rule.get("features").and_then(|f| {
            f.as_object().map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| v.as_bool().map(|b| (k.clone(), b)))
                    .collect()
            })
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate, is_json_rules_allowed, is_typed_rule_allowed, RuleAction, RuleCore};
    use crate::minecraft::vanilla::structs::{OsRule, Rule};
    use crate::utils::env_info::{get_arch_label, get_current_os};
    use proptest::prelude::*;
    use serde_json::json;
    use std::collections::HashMap;

    #[derive(Debug, Clone)]
    struct RuleShape {
        action: RuleAction,
        os: Option<String>,
        arch: Option<String>,
        features: bool,
    }

    fn other_os() -> String {
        if get_current_os() == "windows" {
            "linux".to_string()
        } else {
            "windows".to_string()
        }
    }

    fn other_arch() -> String {
        if get_arch_label() == "x86" {
            "x86_64".to_string()
        } else {
            "x86".to_string()
        }
    }

    fn action_strategy() -> impl Strategy<Value = RuleAction> {
        prop_oneof![Just(RuleAction::Allow), Just(RuleAction::Disallow)]
    }

    fn rule_shape_strategy() -> impl Strategy<Value = RuleShape> {
        (
            action_strategy(),
            prop_oneof![
                Just(None),
                Just(Some(get_current_os().to_string())),
                Just(Some(other_os())),
                Just(Some("plan9".to_string())),
            ],
            prop_oneof![
                Just(None),
                Just(Some(get_arch_label().to_string())),
                Just(Some(other_arch())),
            ],
            any::<bool>(),
        )
            .prop_map(|(action, os, arch, features)| RuleShape {
                action,
                os,
                arch,
                features,
            })
    }

    fn non_matching_rule_strategy() -> impl Strategy<Value = RuleCore> {
        let wrong_os = (
            action_strategy(),
            prop_oneof![Just(Some(other_os())), Just(Some("plan9".to_string()))],
            prop_oneof![Just(None), Just(Some(get_arch_label().to_string())),],
        )
            .prop_map(|(action, os, arch)| RuleCore {
                action,
                os,
                arch,
                features: None,
            });
        let with_features = (
            action_strategy(),
            prop_oneof![Just(None), Just(Some(get_current_os().to_string())),],
            prop_oneof![Just(None), Just(Some(get_arch_label().to_string())),],
            any::<bool>(),
        )
            .prop_map(|(action, os, arch, enabled)| RuleCore {
                action,
                os,
                arch,
                features: Some(HashMap::from([("is_demo_user".to_string(), enabled)])),
            });
        prop_oneof![wrong_os, with_features]
    }

    fn to_core(shape: RuleShape) -> RuleCore {
        RuleCore {
            action: shape.action,
            os: shape.os,
            arch: shape.arch,
            features: shape
                .features
                .then(|| HashMap::from([("is_demo_user".to_string(), true)])),
        }
    }

    fn matching_rule(action: RuleAction) -> RuleCore {
        RuleCore {
            action,
            os: None,
            arch: None,
            features: None,
        }
    }

    fn is_effective(rule: &RuleCore) -> bool {
        let os_ok = rule
            .os
            .as_deref()
            .is_none_or(|name| name == get_current_os());
        let arch_ok = rule
            .arch
            .as_deref()
            .is_none_or(|arch| arch == get_arch_label());
        os_ok && arch_ok && rule.features.is_none()
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn prop_rules_last_match_wins_and_monotone(
            shapes in prop::collection::vec(rule_shape_strategy(), 0..=8),
            action in action_strategy(),
            ignored in non_matching_rule_strategy(),
        ) {
            let rules: Vec<RuleCore> = shapes.into_iter().map(to_core).collect();
            let baseline = evaluate(&rules);

            let mut with_allow = rules.clone();
            with_allow.push(matching_rule(RuleAction::Allow));
            prop_assert!(evaluate(&with_allow), "совпадающее allow должно разрешать");

            let mut with_disallow = rules.clone();
            with_disallow.push(matching_rule(RuleAction::Disallow));
            prop_assert!(!evaluate(&with_disallow), "совпадающее disallow должно запрещать");

            let mut with_action = rules.clone();
            with_action.push(matching_rule(action));
            prop_assert_eq!(evaluate(&with_action), action == RuleAction::Allow);

            let mut with_ignored = rules.clone();
            with_ignored.push(ignored);
            prop_assert_eq!(evaluate(&with_ignored), baseline, "несовпадающее правило не влияет");

            let mut doubled = Vec::with_capacity(rules.len() * 2);
            for rule in &rules {
                doubled.push(rule.clone());
                doubled.push(rule.clone());
            }
            prop_assert_eq!(evaluate(&doubled), baseline, "дублирование правил не влияет");
        }

        #[test]
        fn prop_rules_order_independent_where_semantics_allow(
            shapes in prop::collection::vec(rule_shape_strategy(), 0..=8),
            position in 0usize..=8,
            prepend_action in action_strategy(),
            ignored in non_matching_rule_strategy(),
            uniform_action in action_strategy(),
            uniform_shapes in prop::collection::vec(rule_shape_strategy(), 1..=6),
            shift in 0usize..=6,
        ) {
            let rules: Vec<RuleCore> = shapes.into_iter().map(to_core).collect();
            let baseline = evaluate(&rules);

            let mut inserted = rules.clone();
            inserted.insert(position % (rules.len() + 1), ignored);
            prop_assert_eq!(
                evaluate(&inserted),
                baseline,
                "несовпадающее правило не меняет результат в любой позиции"
            );

            if rules.iter().any(is_effective) {
                let mut prefixed = Vec::with_capacity(rules.len() + 1);
                prefixed.push(matching_rule(prepend_action));
                prefixed.extend(rules.iter().cloned());
                prop_assert_eq!(
                    evaluate(&prefixed),
                    baseline,
                    "правило в начале не перекрывает последующие совпадающие"
                );
            }

            let uniform: Vec<RuleCore> = uniform_shapes
                .into_iter()
                .map(|shape| RuleCore {
                    action: uniform_action,
                    ..to_core(shape)
                })
                .collect();
            let uniform_baseline = evaluate(&uniform);
            let mut rotated = uniform.clone();
            rotated.rotate_left(shift % uniform.len());
            prop_assert_eq!(
                evaluate(&rotated),
                uniform_baseline,
                "порядок однотипных правил не должен влиять"
            );
        }
    }

    fn allow_with_os(os: serde_json::Value) -> bool {
        is_json_rules_allowed(&[json!({ "action": "allow", "os": os })])
    }

    #[test]
    fn matching_arch_is_allowed() {
        assert!(allow_with_os(json!({ "arch": get_arch_label() })));
    }

    #[test]
    fn mismatched_arch_is_ignored() {
        let other = if get_arch_label() == "x86" {
            "x86_64"
        } else {
            "x86"
        };
        assert!(
            !allow_with_os(json!({ "arch": other })),
            "правило с чужой архитектурой не должно пропускаться"
        );
    }

    #[test]
    fn rules_without_arch_are_unaffected() {
        assert!(allow_with_os(json!({})));
        assert_eq!(
            allow_with_os(json!({ "name": "osx" })),
            cfg!(target_os = "macos")
        );
    }

    #[test]
    fn unknown_action_is_disallow() {
        let os = json!({ "name": get_current_os() });
        for action in ["deny", "Allow", "ALLOW", ""] {
            assert!(
                !is_json_rules_allowed(&[json!({ "action": action, "os": os })]),
                "неизвестное действие {action:?} должно запрещать"
            );
        }
        assert!(
            !is_json_rules_allowed(&[json!({ "os": os })]),
            "правило без действия должно запрещать"
        );
    }

    #[test]
    fn typed_rule_with_unknown_action_is_disallow() {
        let rule = Rule {
            action: "bogus".to_string(),
            os: Some(OsRule {
                name: Some(get_current_os().to_string()),
                arch: None,
            }),
            features: None,
        };
        assert!(
            !is_typed_rule_allowed(Some(&[rule])),
            "неизвестное действие в типизированном правиле должно запрещать"
        );
    }

    #[test]
    fn os_and_arch_must_match_together() {
        let arch = get_arch_label();
        let other_arch = if arch == "x86" { "x86_64" } else { "x86" };

        assert!(allow_with_os(
            json!({ "name": get_current_os(), "arch": arch })
        ));
        assert!(
            !allow_with_os(json!({ "name": get_current_os(), "arch": other_arch })),
            "совпадающая os с чужой архитектурой не должна пропускаться"
        );
        assert!(
            !allow_with_os(json!({ "name": "windows", "arch": arch })),
            "чужая os с совпадающей архитектурой не должна пропускаться"
        );
        assert!(!allow_with_os(
            json!({ "name": "windows", "arch": other_arch })
        ));
    }
}
