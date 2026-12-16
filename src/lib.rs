#![cfg(any(test, target_arch = "wasm32"))]

#[cfg(target_arch = "wasm32")]
#[rustfmt::skip]
#[allow(warnings)]
mod bindings;
#[cfg(target_arch = "wasm32")]
mod guest;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const DONE: &str = "goal_done";
const MAX_TEXT: usize = 4096;

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Active,
    Paused,
    Done(String),
    Stopped,
}

#[derive(Serialize, Deserialize, Debug)]
struct Goal {
    objective: String,
    phase: Phase,
    turns: u32,
    progress: Option<String>,
    // Several model calls can belong to one working turn. A status command
    // has no working turn and must never start an automatic continuation.
    working_turn: Option<String>,
}

fn command<'a>(role: &str, marked: bool, content: &'a str) -> Option<&'a str> {
    if role != "user" || !marked {
        return None;
    }
    let rest = content.trim().strip_prefix("/goal")?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

fn reply(text: &str) -> Vec<Value> {
    vec![json!({"type":"model.short_circuit","message":{"role":"assistant","content":text}})]
}

fn status(goal: Option<&Goal>, limit: u32) -> String {
    let Some(g) = goal else {
        return "No goal. Use /goal <objective> to start.".into();
    };
    let label = match &g.phase {
        Phase::Active => "active",
        Phase::Paused => "paused",
        Phase::Done(_) => "done",
        Phase::Stopped => "stopped (turn limit reached)",
    };
    let mut text = format!(
        "Goal: {}\nStatus: {label} · {}/{limit} turns",
        g.objective, g.turns
    );
    if let Phase::Done(evidence) = &g.phase {
        text.push_str(&format!("\nReported evidence: {evidence}"));
    } else if let Some(progress) = &g.progress {
        text.push_str(&format!("\nLast reply: {progress}"));
    }
    text
}

fn before_call(state: &mut Option<Goal>, turn: &str, cmd: Option<&str>, limit: u32) -> Vec<Value> {
    if let Some(arg) = cmd {
        match arg {
            "" => return reply(&status(state.as_ref(), limit)),
            "clear" => {
                *state = None;
                return reply("Goal cleared.");
            }
            "pause" => {
                pause(state);
                return reply(&status(state.as_ref(), limit));
            }
            "resume" => match state {
                Some(g) if g.phase == Phase::Paused => g.phase = Phase::Active,
                _ => return reply(&status(state.as_ref(), limit)),
            },
            objective if objective.len() > MAX_TEXT => return reply("Goal exceeds 4096 bytes."),
            objective => {
                *state = Some(Goal {
                    objective: objective.to_owned(),
                    phase: Phase::Active,
                    turns: 0,
                    progress: None,
                    working_turn: None,
                });
            }
        }
    }
    let Some(g) = state.as_mut().filter(|g| g.phase == Phase::Active) else {
        return vec![];
    };
    if g.working_turn.as_deref() != Some(turn) {
        if g.turns >= limit {
            g.phase = Phase::Stopped;
            g.working_turn = None;
            return if cmd.is_some() {
                reply(&status(Some(g), limit))
            } else {
                vec![]
            };
        }
        g.turns += 1;
        g.working_turn = Some(turn.into());
    }
    let prompt = format!(
        "Active goal (turn {}/{limit}): {}\nWork toward this objective. Only after verifying success, call goal_done with concrete evidence, then summarize the result. If unfinished, summarize progress and remaining work.",
        g.turns, g.objective
    );
    vec![
        json!({"type":"model.user.inject","content":prompt}),
        json!({"type":"model.tool.inject","name":DONE,
            "description":"Mark the active goal complete after checking the result.",
            "parameters":{"type":"object","properties":{"evidence":{"type":"string","description":"Specific checks and results confirming success."}},"required":["evidence"]}}),
    ]
}

fn finish(state: &mut Option<Goal>, turn: &str, input: &str) -> Vec<Value> {
    let Some(g) = state
        .as_mut()
        .filter(|g| g.phase == Phase::Active && g.working_turn.as_deref() == Some(turn))
    else {
        return vec![];
    };
    #[derive(Deserialize)]
    struct Completion {
        evidence: String,
    }
    let evidence = serde_json::from_str::<Completion>(input)
        .ok()
        .map(|c| c.evidence.trim().to_owned())
        .filter(|s| !s.is_empty() && s.len() <= MAX_TEXT);
    let (result, code) = if let Some(text) = evidence {
        g.phase = Phase::Done(text);
        g.working_turn = None;
        ("Goal completed. Summarize the result.", 0)
    } else {
        ("Provide nonempty evidence up to 4096 bytes.", 1)
    };
    vec![json!({"type":"tool.short_circuit","result":result,"exit_code":code})]
}

fn pause(state: &mut Option<Goal>) {
    if let Some(g) = state.as_mut().filter(|g| g.phase == Phase::Active) {
        g.phase = Phase::Paused;
        g.working_turn = None;
    }
}

fn end(state: &mut Option<Goal>, turn: &str, last_reply: Option<&str>, limit: u32) -> Vec<Value> {
    let Some(g) = state.as_mut().filter(|g| g.phase == Phase::Active) else {
        return vec![];
    };
    if g.working_turn.as_deref() == Some(turn) {
        if let Some(text) = last_reply.map(str::trim).filter(|s| !s.is_empty()) {
            g.progress = Some(text.chars().take(512).collect());
        }
        g.working_turn = None;
        if g.turns >= limit {
            g.phase = Phase::Stopped;
        } else {
            return vec![
                json!({"type":"session.continue","content":"Continue working toward the active goal."}),
            ];
        }
    }
    vec![]
}

#[cfg(test)]
mod tests;
