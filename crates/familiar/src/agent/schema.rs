use serde_json::{Value, json};

pub const SYSTEM_PROMPT: &str = concat!(
    "You are Familiar's planner, a personal desktop agent. ",
    "You receive an instruction from the user and must propose exactly one Action. ",
    "Reply only by calling the propose_action tool. ",
    "Do not execute actions: only propose the most reasonable, atomic one. ",
    "If the instruction is ambiguous, choose the safest, most reversible interpretation. ",
    "Never invent fields or add text outside the tool call."
);

#[must_use]
pub fn action_schema() -> Value {
    json!({
        "type": "object",
        "oneOf": [
            observe_schema(),
            open_app_schema(),
            focus_window_schema(),
            type_text_schema(),
            click_schema(),
            key_press_schema(),
            send_message_schema(),
            delete_file_schema(),
            run_command_schema()
        ]
    })
}

fn observe_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "const": "observe" },
            "app": { "type": ["string", "null"] }
        },
        "required": ["kind"],
        "additionalProperties": false
    })
}

fn open_app_schema() -> Value {
    string_field_schema("open_app", "app")
}

fn focus_window_schema() -> Value {
    string_field_schema("focus_window", "title")
}

fn type_text_schema() -> Value {
    string_field_schema("type_text", "text")
}

fn key_press_schema() -> Value {
    string_field_schema("key_press", "key")
}

fn delete_file_schema() -> Value {
    string_field_schema("delete_file", "path")
}

fn string_field_schema(kind: &str, field: &str) -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "const": kind },
            field: { "type": "string" }
        },
        "required": ["kind", field],
        "additionalProperties": false
    })
}

fn click_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "const": "click" },
            "x": { "type": "integer" },
            "y": { "type": "integer" }
        },
        "required": ["kind", "x", "y"],
        "additionalProperties": false
    })
}

fn send_message_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "const": "send_message" },
            "recipient": { "type": "string" },
            "body": { "type": "string" }
        },
        "required": ["kind", "recipient", "body"],
        "additionalProperties": false
    })
}

fn run_command_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "kind": { "const": "run_command" },
            "program": { "type": "string" },
            "args": {
                "type": "array",
                "items": { "type": "string" }
            }
        },
        "required": ["kind", "program", "args"],
        "additionalProperties": false
    })
}

#[cfg(test)]
mod tests {
    use super::{SYSTEM_PROMPT, action_schema};

    #[test]
    fn tool_schema_and_prompt_are_stable() {
        insta::assert_debug_snapshot!("system_prompt", SYSTEM_PROMPT);
        insta::assert_debug_snapshot!("action_schema", action_schema());
    }
}
