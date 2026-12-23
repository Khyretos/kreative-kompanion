use super::notes::Note;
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

/// Err: there is JSON, but it stops half way or has a mistake. A value inside it is not the answer; one after it can be,
/// because code in the prose (`env["HOME" + x]`) looks like JSON with a mistake.
fn first_value(text: &str) -> Result<Option<Value>, ()> {
    let (mut at, mut broken) = (0, false);
    for _ in 0..50 {
        let Some(i) = text[at..].find(['{', '[']).map(|i| at + i) else { break };
        let rest = &text[i..];
        let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
        match values.next() {
            // After something broken, "[2]" in the prose is no answer: an answer has words in it.
            Some(Ok(v)) if !broken || rest[..values.byte_offset()].contains('"') => return Ok(Some(v)),
            Some(Ok(_)) => at = i + values.byte_offset(),
            Some(Err(e)) if e.is_eof() => return Err(()),
            Some(Err(e)) => {
                // Words in brackets fail at the first word. JSON with a mistake has a string before it.
                let line: usize = rest.split_inclusive('\n').take(e.line().saturating_sub(1)).map(str::len).sum();
                let good = (line + e.column()).saturating_sub(1).clamp(1, rest.len());
                if rest.as_bytes()[1..good].contains(&b'"') {
                    broken = true;
                    at = i + closing(rest).ok_or(())?;
                } else {
                    at = i + 1;
                }
            }
            None => break,
        }
    }
    if broken { Err(()) } else { Ok(None) }
}

/// The brackets outside the strings of a piece of JSON: where each one ends, and how deep it is from there on.
fn depths(json: &str) -> impl Iterator<Item = (usize, i32)> + '_ {
    let (mut depth, mut in_string, mut escaped) = (0, false, false);
    json.bytes().enumerate().filter_map(move |(i, b)| {
        if in_string {
            (in_string, escaped) = (escaped || b != b'"', !escaped && b == b'\\');
            return None;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            _ => {}
        }
        matches!(b, b'{' | b'[' | b'}' | b']').then_some((i + 1, depth))
    })
}

/// Where the bracket that `json` starts with is closed.
fn closing(json: &str) -> Option<usize> {
    depths(json).find(|(_, depth)| *depth == 0).map(|(end, _)| end)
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
        _ => plain_steps(text).into_iter().map(|what| PlanStep { what, ..Default::default() }).take(8).collect(),
    };
    let real: Vec<PlanStep> = steps.iter().filter(|s| !look_only(&s.what)).cloned().collect();
    if real.is_empty() { steps } else { real }
}

/// The steps of an answer without whole JSON, each once: a model that got stuck repeats one line until its limit.
fn plain_steps(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    fallback_plan(text).into_iter().filter(|l| seen.insert(l.clone())).collect()
}

/// Two letters next to each other: a line with only a date or a number is no step.
fn has_word(line: &str) -> bool {
    line.chars().zip(line.chars().skip(1)).any(|(a, b)| a.is_alphabetic() && b.is_alphabetic())
}

/// A JSON plan that was cut off or has a mistake: every whole "step" or "title" text in it, not its brackets.
/// As in plan_item, an object with both is one step: its "step".
fn steps_in_broken(text: &str) -> Vec<String> {
    let mut keys: Vec<(usize, &str)> = ["\"step\"", "\"title\""].iter().flat_map(|k| text.match_indices(k)).collect();
    keys.sort_unstable();
    let mut found: Vec<(bool, String)> = Vec::new();
    let mut end = 0; // of the last text that was read
    for (i, key) in keys {
        let Some(value) = text[i + key.len()..].trim_start().strip_prefix(':') else { continue };
        if i < end {
            continue; // words inside that text
        }
        let mut strings = serde_json::Deserializer::from_str(value).into_iter::<String>();
        let what = match strings.next() {
            Some(Ok(s)) => s.trim().to_string(),
            Some(Err(e)) if !e.is_eof() => continue,
            _ => String::new(), // cut off here: its title is not the step either
        };
        let is_step = key == "\"step\"";
        let between: Vec<i32> = depths(&text[end..i]).map(|(_, depth)| depth).collect();
        let same_object = between.iter().all(|d| *d >= 0) && between.last().is_none_or(|d| *d == 0);
        match found.last_mut() {
            Some(last) if same_object => {
                if is_step && !last.0 {
                    *last = (true, what);
                }
            }
            _ => found.push((is_step, what)),
        }
        end = text.len() - value.len() + strings.byte_offset();
    }
    found.into_iter().map(|(_, what)| what).filter(|what| !what.is_empty()).collect()
}

fn fallback_plan(text: &str) -> Vec<String> {
    if look(text).is_err() {
        let cut = steps_in_broken(text);
        if !cut.is_empty() {
            return cut;
        }
    }
    let lines: Vec<&str> = text.lines().filter(|l| has_word(l) && !l.trim_start().starts_with("```")).collect();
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
    pub findings: Vec<Note>,
}

/// Reviews text for approval status.
pub fn review(text: &str) -> Review {
    let val = json_in(text);

    if let Some(Value::Object(obj)) = val {
        if let Some(ok_val) = obj.get("ok") {
            let ok = ok_val.as_bool().unwrap_or(false);
            
            // Handle findings: if missing, treat as empty list
            let findings_val = obj.get("findings");
            let findings: Vec<Note> = findings_val.and_then(Value::as_array).map(|a| a.iter().filter_map(super::notes::read).collect()).unwrap_or_default();
            
            return Review { ok, findings };
        }
    }

    if let Some(said) = text_of_broken(text) {
        return Review { ok: false, findings: vec![Note::said(said)] };
    }

    // Fallback: check for "LGTM" or "looks good"
    let lower_text = text.to_lowercase();
    let has_good = lower_text.contains("lgtm") || lower_text.contains("looks good");
    
    if has_good {
        return Review { ok: true, findings: Vec::new() };
    }

    // ok false with the whole trimmed text (first 2000 chars) as one finding
    let finding = text.trim().chars().take(2000).collect::<String>();
    Review { ok: false, findings: vec![Note::said(finding)] }
}

/// What the reviewer says in JSON with a mistake (a quote that is not escaped, an end that is missing): the user and the
/// next round read the sentence, not the JSON around it. Everything after the first "text" is kept, so nothing is lost.
fn text_of_broken(text: &str) -> Option<String> {
    let (before, rest) = text.split_once("\"text\":")?;
    if !before.contains("\"ok\"") {
        return None;
    }
    let said = rest.trim().trim_start_matches('"').trim_end_matches(|c: char| c.is_whitespace() || "`}]".contains(c));
    let said = said.strip_suffix('"').unwrap_or(said).replace("\\n", "\n").replace("\\\"", "\"");
    Some(said.trim().chars().take(2000).collect()).filter(|s: &String| !s.is_empty())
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
    fn a_stuck_models_lines_are_no_steps() {
        assert_eq!(plan(&" 2023-01-15T18:00:00.000Z\n".repeat(80)), Vec::new());
        let whats = |t: &str| plan(t).into_iter().map(|s| s.what).collect::<Vec<_>>();
        assert_eq!(whats("1. Add rate\n2. Add rate\n3. Add rate\n4. Add a test"), ["Add rate", "Add a test"]);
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
        assert_eq!(rev.findings, vec![Note::said("f".into())]);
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
    fn a_title_and_a_step_in_one_broken_object_are_one_step() {
        let steps = |t: &str| plan(t).into_iter().map(|s| s.what).collect::<Vec<_>>();
        assert_eq!(steps(r#"[{"title": "Prices", "step": "add the discount"},]"#), ["add the discount"]);
        assert_eq!(steps(r#"[{"step": "add the discount", "files": ["a.py"], "title": "Prices"}, {"title": "write } the docs"},]"#), ["add the discount", "write } the docs"]);
        assert_eq!(steps(r#"[{"step": "a"}, {"title": "Prices", "step": "add th"#), ["a"]);
        assert_eq!(steps(r#"[{"step": "a"}, {"title": "Prices", "step":"#), ["a"]);
    }

    #[test]
    fn code_in_the_prose_does_not_hide_the_answer() {
        assert_eq!(json_in(r#"Check env["HOME" + dir] first: {"ok": true}"#), Some(serde_json::json!({"ok": true})));
        assert_eq!(json_in(r#"Check env["HOME" + dir] first."#), None);
        // Something inside broken JSON, or a number in brackets after it, is still no answer.
        assert_eq!(json_in(r#"[{"step": "a"}, {"step": "b"},] as in [2]"#), None);
        assert_eq!(json_in(r#"{"a \" ]": "}", "b": ["c"],} "#), None);
    }

    #[test]
    fn a_plan_step_keeps_its_area() {
        let plan = plan(r#"[{"step": "add the button", "done_when": "the button shows", "area": "worker/web"}, "write the docs"]"#);
        assert_eq!(plan[0].area, "worker/web");
        assert_eq!(plan[1].area, "");
    }

    /// Both came from a local model: a quote inside the sentence, and an answer without its end.
    #[test]
    fn a_review_with_a_mistake_in_its_json_reads_as_a_sentence() {
        let r = review(r#"{"ok": false, "findings": [{"file": "prices.py", "quote": "def d(a):\n    return a", "text": "The task's "Done when" says that `d` has a \"test\"."}]}"#);
        assert!(!r.ok);
        assert_eq!(r.findings[0].text, "The task's \"Done when\" says that `d` has a \"test\".");
        let r = review(r#"{"ok": false, "findings": [{"file": "prices.py", "text": "No commit is shown."}"#);
        assert_eq!((r.ok, r.findings[0].text.as_str()), (false, "No commit is shown."));
        let r = review(r#"{"ok": true, "findings": [{"text": "looks good "but" broken"}]"#);
        assert!(!r.ok, "a broken answer never passes a task");
    }
}
