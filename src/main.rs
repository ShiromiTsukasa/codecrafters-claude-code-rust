use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde_json::{Value, json};
use serde::{Serialize, Deserialize};
use std::{env, ffi::OsString, path::Path, process};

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
    function: ToolCallFunction
}

#[derive(Deserialize)]
struct ToolCallFunction {
    name: String,
    arguments: String
}

#[derive(Deserialize)]
struct ReadFileToolCallArgument {
    file_path: OsString,
}

#[derive(Serialize)]
enum ToolCallResult {
    ReadFileToolCallResult {
        content: String
    },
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

    let config = OpenAIConfig::new()
        .with_api_base(base_url)
        .with_api_key(api_key);

    let client = Client::with_config(config);

    #[allow(unused_variables)]
    let response: Value = client
        .chat()
        .create_byot(json!({
            "messages": [
                {
                    "role": "user",
                    "content": args.prompt
                }
            ],
            "model": "anthropic/claude-haiku-4.5",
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

    // You can use print statements as follows for debugging, they'll be visible when running tests.
    eprintln!("Logs from your program will appear here!");

    // TODO: Uncomment the lines below to pass the first stage
    if let Some(tool_calls) = response["choices"][0]["tool_calls"].as_array() {
        for tool_call_value in tool_calls {
            if let Some(tool_call_str) = tool_call_value.as_str() {
                let tool_call = serde_json::from_str::<ToolCall>(tool_call_str)?;
                let result = handle_tool_call(&tool_call)?;
                println!("{}", serde_json::to_string(&result)?);
            }
        }    
    }
    // if let Some(content) = response["choices"][0]["message"]["content"].as_str() {
    //     println!("{}", content);
    // }

    Ok(())
}

fn handle_tool_call(tool_call: &ToolCall) -> Result<ToolCallResult, Box<dyn std::error::Error>> {
    match tool_call.function.name.as_str() {
        "read_file" => {
            let args = serde_json::from_str::<ReadFileToolCallArgument>(&tool_call.function.arguments)?;
            let content = std::fs::read_to_string(&args.file_path)?;
            return Ok(ToolCallResult::ReadFileToolCallResult {
                content
            })
        },
        _ => unreachable!()
    }
}
