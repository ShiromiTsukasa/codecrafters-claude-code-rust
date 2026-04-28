use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    path::{Display, Path},
    process::{self, Command},
};

use crate::tool_spec::{
    FunctionToolSpecificationParameter, FunctionToolSpecificationParameters, JsonType,
    ToolSpecification,
};

mod tool_spec;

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

#[derive(Deserialize)]
struct WriteFileToolCallArgument {
    file_path: String,
    content: String,
}

#[derive(Deserialize)]
struct ExecBashCmdToolCallArgument {
    command: String,
}

enum ToolCallResult {
    ReadFileToolCallResult { content: String },
    WriteFileToolCallResult { file_name: String },
    ExecBashCmdToolCallResult { stdout: String, stderr: String },
}

// impl Serialize for ToolCallResult {
//     fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
//     where
//         S: serde::Serializer,
//     {
//         match self {
//             Self::ReadFileToolCallResult { content } => serializer.serialize_str(content),
//             Self::WriteFileToolCallResult { file_name, file_bytes} => serializer.serialize_str(format!("Written to {file_name} ({file_bytes} bytes)").as_str()),
//         }
//     }
// }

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
                    ToolSpecification::Function {
                        name: "read_file".to_string(),
                        description: "Read and return the contents of a file".to_string(),
                        parameters: FunctionToolSpecificationParameters {
                            params: vec![
                                FunctionToolSpecificationParameter {
                                    name: "file_path".to_string(),
                                    r#type: JsonType::String,
                                    description: "The path of the file to read".to_string(),
                                    required: true,
                                }
                            ]
                        }
                    },
                    ToolSpecification::Function {
                        name: "write_file".to_string(),
                        description: "Write content to a file".to_string(),
                        parameters: FunctionToolSpecificationParameters { params: vec![
                            FunctionToolSpecificationParameter {
                                name: "file_path".to_string(),
                                description: "The path of the file to write to".to_string(),
                                r#type: JsonType::String,
                                required: true,
                            },
                            FunctionToolSpecificationParameter {
                                name: "content".to_string(),
                                description: "The content to write to the file".to_string(),
                                r#type: JsonType::String,
                                required: true,
                            },
                            ] },
                        },
                        ToolSpecification::Function {
                            name: "exec_bash_cmd".to_string(),
                            description: "Execute a bash shell command".to_string(),
                            parameters: FunctionToolSpecificationParameters {params: vec![
                                FunctionToolSpecificationParameter {
                                    name: "command".to_string(),
                                    description: "The command to execute".to_string(),
                                    r#type: JsonType::String,
                                    required: true,
                                }
                            ]}
                        }
                    // {
                    //     "type": "function",
                    //     "function": {
                    //         "name": "read_file",
                    //         "description": "Read and return the contents of a file",
                    //         "parameters": {
                    //             "type": "object",
                    //             "properties": {
                    //                 "file_path": {
                    //                     "type": "string",
                    //                     "description": "The path of the file to read",
                    //                 }
                    //             },
                    //             "required": ["file_path"]
                    //         },
                    //     }
                    // },
                    // {
                    //     "type": "function",
                    //     "function": {

                    //     }
                    // }
                ]
            }))
            .await?;
        eprintln!("{}", response);

        let mut assistant_message = json!({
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
                    ToolCallResult::WriteFileToolCallResult { file_name } => messages.push(json!({
                        "role": "tool",
                        "tool_call_id": tool_call.id,
                        "content": format!("Written to {file_name}")
                    })),
                    ToolCallResult::ExecBashCmdToolCallResult { stdout, stderr } => messages.push(json!({
                        "role": "tool",
                        "tool_call_id": tool_call.id,
                        "content": format!("Stdout:\r\n{stdout}\r\n\r\nStderr:\r\n{stderr}")
                    }))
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
        "write_file" => {
            let args =
                serde_json::from_str::<WriteFileToolCallArgument>(&tool_call.function.arguments)?;
            std::fs::write(&args.file_path, &args.content)?;
            Ok(ToolCallResult::WriteFileToolCallResult {
                file_name: args.file_path,
            })
        }
        "exec_bash_cmd" => {
            let args = serde_json::from_str::<ExecBashCmdToolCallArgument>(&tool_call.function.arguments)?;
            let cmd = Command::new("/bin/bash").args(vec![
                "-c",
                &args.command
            ]).output().expect("to not fail");
            Ok(ToolCallResult::ExecBashCmdToolCallResult { stdout: String::from_utf8(cmd.stdout)?, stderr: String::from_utf8(cmd.stderr)? })
        }
        _ => unreachable!(),
    }
}
