use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    path::{Display, Path},
    process,
};

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
    #[arg(short = 'p', long)]
    prompt: String,
}

#[derive(Deserialize)]
struct ToolCall {
    id: String,
    r#type: String,
    function: ToolCallFunction,
}

#[derive(Deserialize)]
struct ToolCallFunction {
    name: String,
    arguments: String,
}

#[derive(Deserialize)]
struct ReadFileToolCallArgument {
    file_path: String,
}

enum ToolCallResult {
    ReadFileToolCallResult { content: String },
}

impl Serialize for ToolCallResult {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::ReadFileToolCallResult { content } => serializer.serialize_str(content),
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let base_url = env::var("OPENROUTER_BASE_URL")
        .unwrap_or_else(|_| "https://openrouter.ai/api/v1".to_string());

    let api_key = env::var("OPENROUTER_API_KEY").unwrap_or_else(|_| {
        eprintln!("OPENROUTER_API_KEY is not set");
        process::exit(1);
    });

    let model =
        env::var("OPENROUTER_MODEL").unwrap_or_else(|_| "anthropic/claude-haiku-4.5".to_string());

    let config = OpenAIConfig::new()
        .with_api_base(base_url)
        .with_api_key(api_key);

    let client = Client::with_config(config);
    let mut messages = vec![
        json!({
            "role": "system",
            "content": r#"All tool calls must be in the following form:
{
    "id": string,
    "type": "function",
    "function": {
        "name": string,
        "arguments": <json-encoded string of arguments>
    }
}"#
        }),
        json!({
            "role": "user",
            "content": args.prompt
        }),
    ];

    let mut should_die = false;
    while !should_die {
        #[allow(unused_variables)]
        let response: Value = client
            .chat()
            .create_byot(json!({
                "messages": json!(messages),
                "using_openai_tools": true,
                // "model": "anthropic/claude-haiku-4.5",
                "model": model,
                "tools": [
                    {
                        "type": "function",
                        "function": {
                            "name": "read_file",
                            "description": "Read and return the contents of a file",
                            "parameters": {
                                "type": "object",
                                "properties": {
                                    "file_path": {
                                        "type": "string",
                                        "description": "The path of the file to read",
                                    }
                                },
                                "required": ["file_path"]
                            },
                        }
                    }
                ]
            }))
            .await?;
        eprintln!("{}", response);

        let mut assistant_message= json!({
            "role": "assistant",
            "content": response["choices"][0]["message"]["content"],
        });

        let tool_calls = response["choices"][0]["message"]["tool_calls"].as_array();
        if tool_calls.is_none_or(|x| x.len() == 0) {
            messages.push(assistant_message);
            print_content(&response);
            should_die = true;
        } else {
            assistant_message["tool_calls"] = json!(tool_calls.unwrap());
            messages.push(assistant_message);
            
            for tool_call_value in tool_calls.unwrap() {
                eprintln!("invoking: {}", tool_call_value);
                let tool_call = serde_json::from_value::<ToolCall>(tool_call_value.clone())?;
                let result = handle_tool_call(&tool_call)?;
                match result {
                    ToolCallResult::ReadFileToolCallResult { content } => {
                        // println!("{}", content)
                        messages.push(json!({
                            "role": "tool",
                            "tool_call_id": tool_call.id,
                            "content": content
                        }));
                    }
                }
            }
        }
        // if let Some(content) = response["choices"][0]["message"]["content"].as_str() {
        //     println!("{}", content);
        // }
    }

    Ok(())
}

fn print_content(response: &Value) {
    if let Some(content) = response["choices"][0]["message"]["content"].as_str() {
        println!("{}", content);
    }
}

fn handle_tool_call(tool_call: &ToolCall) -> Result<ToolCallResult, Box<dyn std::error::Error>> {
    match tool_call.function.name.as_str() {
        "read_file" => {
            let args =
                serde_json::from_str::<ReadFileToolCallArgument>(&tool_call.function.arguments)?;
            let content = std::fs::read_to_string(&args.file_path)?;
            return Ok(ToolCallResult::ReadFileToolCallResult { content });
        }
        _ => unreachable!(),
    }
}
