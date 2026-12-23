use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlanStep {
    pub what: String,
    pub done_when: String,
    /// The area of work ("worker/web"); empty when the planner gave none.
    pub area: String,
}

/// Extracts the first JSON value from text: the whole text, else what stands in a ```json block, else the first value
/// in the prose. Text around it, and marks inside its strings, do no harm. None when the JSON was cut off or is broken.
pub fn json_in(text: &str) -> Option<Value> {
    look(text).ok().flatten()
}

/// Err as in first_value.
fn look(text: &str) -> Result<Option<Value>, ()> {
    if let Ok(v) = serde_json::from_str(text.trim()) {
        return Ok(Some(v));
    }
    if let Some(i) = text.find("```json") {
        match first_value(&text[i + 7..]) {
            Ok(None) => {}
            found => return found,
        }
    }
    first_value(text)
}

/// Err: there is JSON, but it stops half way or has a mistake. A value inside it is not the answer.
fn first_value(text: &str) -> Result<Option<Value>, ()> {
    for (i, _) in text.match_indices(['{', '[']).take(50) {
        let rest = &text[i..];
        match serde_json::Deserializer::from_str(rest).into_iter::<Value>().next() {
            Some(Ok(v)) => return Ok(Some(v)),
            Some(Err(e)) if e.is_eof() => return Err(()),
            Some(Err(e)) => {
                // Words in brackets fail at the first word. JSON with a mistake has a string before it.
                let line: usize = rest.split_inclusive('\n').take(e.line().saturating_sub(1)).map(str::len).sum();
                let good = (line + e.column()).saturating_sub(1).clamp(1, rest.len());
                if rest.as_bytes()[1..good].contains(&b'"') {
                    return Err(());
                }
            }
            None => return Ok(None),
        }
    }
    Ok(None)
}

/// One plan item: a string, or an object with "step"/"title" and an optional
/// "done_when"/"doneWhen"/"done". None when the step text is empty.
fn plan_item(v: &Value) -> Option<PlanStep> {
    let field = |keys: &[&str]| keys.iter().find_map(|k| v.get(*k).and_then(Value::as_str)).unwrap_or("").trim().to_string();
    let (what, done_when, area) = match v {
        Value::String(s) => (s.trim().to_string(), String::new(), String::new()),
        Value::Object(_) => (field(&["step", "title"]), field(&["done_when", "doneWhen", "done"]), field(&["area"])),
        _ => return None,
    };
    (!what.is_empty()).then_some(PlanStep { what, done_when, area })
}

/// Returns true if the step only looks at something; the worker does that anyway.
fn look_only(what: &str) -> bool {
    let lower = what.to_lowercase();
    let first_word = lower.split_whitespace().next().unwrap_or("").to_string();

    // Verbs that are purely observational
    const OBSERVE: &[&str] = &["open", "read", "locate", "find", "look", "view", "inspect", "examine", "review"];
    if OBSERVE.contains(&first_word.as_str()) {
        return true;
    }

    // "run/verify/confirm/check" + "test"/"check"
    if ["run", "verify", "confirm", "check"].contains(&first_word.as_str())
        && (lower.contains("test") || lower.contains("check"))
    {
        return true;
    }

    false
}

/// Parses a plan from JSON (an array of steps, or {"steps": [...]}) or falls back to list
/// markers. Look-only steps are dropped unless nothing else is left.
pub fn plan(text: &str) -> Vec<PlanStep> {
    let steps: Vec<PlanStep> = match json_in(text) {
        Some(Value::Array(arr)) => arr.iter().filter_map(plan_item).take(8).collect(),
        Some(Value::Object(obj)) => match obj.get("steps") {
            Some(Value::Array(arr)) => arr.iter().filter_map(plan_item).take(8).collect(),
            _ => Vec::new(),
        },
        _ => fallback_plan(text).into_iter().map(|what| PlanStep { what, ..Default::default() }).take(8).collect(),
    };
    let real: Vec<PlanStep> = steps.iter().filter(|s| !look_only(&s.what)).cloned().collect();
    if real.is_empty() { steps } else { real }
}

fn fallback_plan(text: &str) -> Vec<String> {
    // A JSON plan that was cut off or has a mistake: every whole "step" or "title" text in it, not its brackets.
    if look(text).is_err() {
        let mut keys: Vec<usize> = ["\"step\"", "\"title\""].iter().flat_map(|k| text.match_indices(k).map(|(i, k)| i + k.len())).collect();
        keys.sort_unstable();
        let after = |i: usize| text[i..].trim_start().strip_prefix(':');
        let cut: Vec<String> = keys.into_iter().filter_map(|i| serde_json::Deserializer::from_str(after(i)?).into_iter::<String>().next()?.ok()).collect();
        if !cut.is_empty() {
            return cut;
        }
    }
    let lines: Vec<&str> = text.lines().filter(|l| l.contains(char::is_alphanumeric) && !l.trim_start().starts_with("```")).collect();
    let mut result = Vec::new();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut stripped = trimmed.to_string();
        
        // Check for "- " or "* "
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            stripped = trimmed[1..].to_string();
        } 
        // Check for "N." or "N)" where N is digits
        else if let Some(stripped_part) = trimmed.strip_prefix(|c: char| c.is_ascii_digit()) {
             if stripped_part.starts_with('.') || stripped_part.starts_with(')') {
                 stripped = stripped_part[1..].to_string();
             }
        }

        if !stripped.is_empty() {
            // Trim again to remove any trailing spaces left after stripping the marker
            stripped = stripped.trim().to_string();
            result.push(stripped);
            if result.len() >= 8 {
                break;
            }
        }
    }

    result
}

#[derive(Debug, Clone)]
pub struct Review {
    pub ok: bool,
    pub findings: Vec<String>,
}

/// Reviews text for approval status.
pub fn review(text: &str) -> Review {
    let val = json_in(text);

    if let Some(Value::Object(obj)) = val {
        if let Some(ok_val) = obj.get("ok") {
            let ok = ok_val.as_bool().unwrap_or(false);
            
            // Handle findings: if missing, treat as empty list
            let findings_val = obj.get("findings");
            let findings: Vec<String> = match findings_val {
                Some(v) => v
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|item| item.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            
            return Review { ok, findings };
        }
    }

    // Fallback: check for "LGTM" or "looks good"
    let lower_text = text.to_lowercase();
    let has_good = lower_text.contains("lgtm") || lower_text.contains("looks good");
    
    if has_good {
        return Review { ok: true, findings: Vec::new() };
    }

    // ok false with the whole trimmed text (first 2000 chars) as one finding
    let finding = text.trim().chars().take(2000).collect::<String>();
    Review { ok: false, findings: vec![finding] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_in_fenced() {
        let text = r#"
```json
{"key": "value"}
```
"#;
        assert!(matches!(json_in(text), Some(Value::Object(_))));
    }

    #[test]
    fn test_json_in_prose_wrapped() {
        let text = r#"Here is some text:
```
{"key": "value"}
```
More text."#;
        assert!(matches!(json_in(text), Some(Value::Object(_))));
    }

    #[test]
    fn test_plan_array() {
        let text = r#"["a", "b"]"#;
        let plan = plan(text);
        assert_eq!(plan, vec![PlanStep { what: "a".to_string(), done_when: String::new(), ..Default::default() }, PlanStep { what: "b".to_string(), done_when: String::new(), ..Default::default() }]);
    }

    #[test]
    fn test_plan_object_steps() {
        let text = r#"{"steps":[{"step":"x"},{"step":"y"}]}"#;
        let plan = plan(text);
        assert_eq!(plan, vec![PlanStep { what: "x".to_string(), done_when: String::new(), ..Default::default() }, PlanStep { what: "y".to_string(), done_when: String::new(), ..Default::default() }]);
    }

    #[test]
    fn test_plan_numbered_list() {
        let text = "1. one\n2. two\n3. three";
        let plan = plan(text);
        assert_eq!(plan, vec![PlanStep { what: "one".to_string(), done_when: String::new(), ..Default::default() }, PlanStep { what: "two".to_string(), done_when: String::new(), ..Default::default() }, PlanStep { what: "three".to_string(), done_when: String::new(), ..Default::default() }]);
    }

    #[test]
    fn test_plan_with_done_when() {
        let text = r#"[{"step":"add char_count","done_when":"char_count(\"a b\") == 2"}]"#;
        let plan = plan(text);
        assert_eq!(plan, vec![PlanStep { what: "add char_count".to_string(), done_when: "char_count(\"a b\") == 2".to_string(), ..Default::default() }]);
    }

    #[test]
    fn test_plan_alternate_done_when_keys() {
        let text = r#"{"steps":[{"title":"x","doneWhen":"y"}]}"#;
        let plan = plan(text);
        assert_eq!(plan, vec![PlanStep { what: "x".to_string(), done_when: "y".to_string(), ..Default::default() }]);
    }

    #[test]
    fn look_only_steps_are_dropped() {
        let whats = |t: &str| plan(t).into_iter().map(|s| s.what).collect::<Vec<_>>();
        // The demo run's planner wrote an "open and locate" step and a "run the tests" step.
        assert_eq!(
            whats(r#"["Open names.py and locate full_name", "Add initials() below full_name", "Run python3 -m unittest to check"]"#),
            ["Add initials() below full_name"]
        );
        assert_eq!(whats("1. Find the route\n2. Add the route"), ["Add the route"]);
        // Nothing else left: keep them.
        assert_eq!(whats(r#"["Read the config"]"#), ["Read the config"]);
        // Running something that is not a test is a real step.
        assert_eq!(whats(r#"["Run npm install", "Add the route"]"#), ["Run npm install", "Add the route"]);
    }

    #[test]
    fn test_plan_skip_empty_steps() {
        let text = r#"["a", {"step":"  "}, "b"]"#;
        let plan = plan(text);
        assert_eq!(plan, vec![PlanStep { what: "a".to_string(), done_when: String::new(), ..Default::default() }, PlanStep { what: "b".to_string(), done_when: String::new(), ..Default::default() }]);
    }

    #[test]
    fn test_review_ok_true() {
        let text = r#"{"ok":true}"#;
        let rev = review(text);
        assert!(rev.ok);
        assert!(rev.findings.is_empty());
    }

    #[test]
    fn test_review_ok_false() {
        let text = r#"{"ok":false,"findings":["f"]}"#;
        let rev = review(text);
        assert!(!rev.ok);
        assert_eq!(rev.findings, vec!["f"]);
    }

    #[test]
    fn test_review_plain_good() {
        let text = "Looks good.";
        let rev = review(text);
        assert!(rev.ok);
        assert!(rev.findings.is_empty());
    }

    const FENCED: &str = "Here is the plan:\n```json\n[\n  {\n    \"step\": \"add `discounted` to prices.py\",\n    \"done_when\": \"it is [there]\"\n  },\n  {\n    \"step\": \"write CHANGES.md\",\n    \"done_when\": \"\"\n  }\n]\n```\nDone.";

    #[test]
    fn a_plan_of_objects_in_a_code_block_is_read_as_steps() {
        let steps = |t: &str| plan(t).into_iter().map(|s| s.what).collect::<Vec<_>>();
        assert_eq!(steps(FENCED), ["add `discounted` to prices.py", "write CHANGES.md"]);
        assert_eq!(steps(&FENCED.replace("```json", "").replace("```", "")), ["add `discounted` to prices.py", "write CHANGES.md"]);
        // Cut off in the second object's last field: both steps are there, and no brackets.
        let cut = &FENCED[..FENCED.rfind("done_when").unwrap()];
        assert_eq!(steps(cut), ["add `discounted` to prices.py", "write CHANGES.md"]);
        assert_eq!(steps("```\n1. one thing\n]\n```"), ["one thing"]);
        // One object per line, or all on one line with a comma too many.
        assert_eq!(steps("```json\n[\n{\"step\": \"a\", \"done_when\": \"b\"},\n{\"step\": \"c\"},\n{\"step\": \"d"), ["a", "c"]);
        assert_eq!(steps(r#"[{"step":"a"},{"step":"b"},]"#), ["a", "b"]);
        assert_eq!(steps("[\n  {\n    \"title\": \"a\",\n    \"done_when\": \"b\"\n  },\n]"), ["a"]);
        // Words that only look like it are a plan in words.
        assert_eq!(steps("1. Add \"step\": \"build\" to ci.json\n2. Write the docs"), ["Add \"step\": \"build\" to ci.json", "Write the docs"]);
    }

    #[test]
    fn json_after_words_in_brackets_is_found_and_cut_off_json_is_none() {
        assert_eq!(json_in("See [the task] {x}: {\"ok\": false}"), Some(serde_json::json!({"ok": false})));
        assert_eq!(json_in("{\"ok\": false, \"findings\": [{\"text\": \"a\"}, {\"te"), None);
        assert_eq!(json_in("Changes [2] files:\n```json\n[{\"step\": \"a\"}, {\"st"), None);
        assert_eq!(json_in("{\"ok\": false, \"findings\": [{\"text\": \"a\"},]}"), None, "one finding is not the review");
    }

    #[test]
    fn a_plan_step_keeps_its_area() {
        let plan = plan(r#"[{"step": "add the button", "done_when": "the button shows", "area": "worker/web"}, "write the docs"]"#);
        assert_eq!(plan[0].area, "worker/web");
        assert_eq!(plan[1].area, "");
    }
}
