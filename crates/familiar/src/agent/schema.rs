use serde_json::{Value, json};

pub const SYSTEM_PROMPT: &str = concat!(
    "Sos el planificador de Familiar, un agente de escritorio personal. ",
    "Recibís una instrucción del usuario y tenés que proponer exactamente una Action. ",
    "Respondé únicamente llamando a la herramienta propose_action. ",
    "No ejecutes acciones: solo proponé la más razonable y atómica. ",
    "Si la instrucción es ambigua, elegí la interpretación más segura y reversible. ",
    "Nunca inventes campos ni agregues texto fuera de la llamada a la herramienta."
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
