use super::*;
use bindings::{sakanacode::middleware::host, Guest};
use sakanacode_sdk::middleware::{MiddlewareEventEnvelope, MiddlewareEventPayload as Payload};

struct Component;

impl Guest for Component {
    fn slash_commands(_: String) -> String {
        json!({"commands":[{"name":"goal","descriptions":{"":"Set or inspect a goal: /goal [objective | pause | resume | clear]"}}]}).to_string()
    }

    fn handle(event_json: String) -> String {
        let event: MiddlewareEventEnvelope =
            serde_json::from_str(&event_json).expect("middleware v0 event");
        let original = host::get_state();
        let mut state: Option<Goal> = serde_json::from_str(&original).unwrap_or_default();
        let parameters: Value = serde_json::from_str(&host::parameters()).unwrap_or_default();
        let limit = parameters["max_turns"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(10)
            .max(1);
        let actions = match (event.turn_id.as_deref(), &event.payload) {
            (Some(turn), Payload::ModelBeforeCallPayload(p)) => {
                let cmd = p
                    .messages
                    .last()
                    .and_then(|m| command(&m.role, m.is_cmd, m.content.as_deref()?));
                let actions = before_call(&mut state, turn, cmd, limit);
                if p.tools.iter().any(|t| t.name == DONE)
                    && state
                        .as_ref()
                        .is_some_and(|g| g.working_turn.as_deref() == Some(turn))
                {
                    pause(&mut state);
                    reply("Goal paused because another tool already uses goal_done.")
                } else {
                    actions
                }
            }
            (Some(turn), Payload::ToolBeforeExecutePayload(p)) if p.tool_name == DONE => {
                finish(&mut state, turn, &p.tool_input)
            }
            (_, Payload::TurnCancelPayload(_)) => {
                pause(&mut state);
                vec![]
            }
            (Some(turn), Payload::TurnEndPayload(p)) => end(
                &mut state,
                turn,
                p.final_reply.as_ref().and_then(|m| m.content.as_deref()),
                limit,
            ),
            _ => vec![],
        };
        let updated = serde_json::to_string(&state).unwrap();
        if updated != original {
            host::set_state(&updated);
        }
        json!({"plugin_api":"sakanacode.middleware.v0","invocation_id":event.invocation_id,"actions":actions}).to_string()
    }
}
bindings::export!(Component with_types_in bindings);
