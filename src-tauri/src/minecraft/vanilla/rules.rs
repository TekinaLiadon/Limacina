use crate::minecraft::rules::is_typed_rule_allowed;
use crate::minecraft::vanilla::structs::Rule;

pub fn is_rule_allowed(rules: Option<&[Rule]>) -> bool {
    is_typed_rule_allowed(rules)
}

#[cfg(test)]
mod tests;
