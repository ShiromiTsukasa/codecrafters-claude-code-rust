use serde::{
    Serialize,
    ser::{self, SerializeMap},
};

pub enum ToolSpecification {
    Function {
        name: String,
        description: String,
        parameters: FunctionToolSpecificationParameters,
    },
}

impl Serialize for ToolSpecification {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        match self {
            Self::Function {
                name,
                description,
                parameters,
            } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("type", "function")?;
                struct AsStruct<'a> {
                    name: &'a String,
                    description: &'a String,
                    parameters: &'a FunctionToolSpecificationParameters,
                }
                impl<'a> Serialize for AsStruct<'a> {
                    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
                    where
                        S: ser::Serializer,
                    {
                        let mut map = serializer.serialize_map(Some(3))?;
                        map.serialize_entry("name", self.name)?;
                        map.serialize_entry("description", self.description)?;
                        map.serialize_entry("parameters", self.parameters)?;
                        map.end()
                    }
                }
                map.serialize_entry(
                    "function",
                    &AsStruct {
                        name,
                        description,
                        parameters,
                    },
                )?;
                map.end()
            }
        }
    }
}

pub struct FunctionToolSpecificationParameters {
    pub params: Vec<FunctionToolSpecificationParameter>,
}

impl Serialize for FunctionToolSpecificationParameters {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.params.len()))?;
        map.serialize_entry("type", "object")?;
        let required_keys = self
            .params
            .iter()
            .filter(|x| x.required)
            .map(|x| x.name.clone())
            .collect::<Vec<String>>();
        map.serialize_entry("required", &required_keys)?;

        struct AsMap<'a>(&'a [FunctionToolSpecificationParameter]);
        impl<'a> Serialize for AsMap<'a> {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: ser::Serializer,
            {
                let mut map = serializer.serialize_map(Some(self.0.len()))?;
                for b in self.0 {
                    map.serialize_entry(&b.name, b)?;
                }
                map.end()
            }
        }

        map.serialize_entry("properties", &AsMap(&self.params))?;
        map.end()
    }
}

pub enum JsonType {
    String,
    Number,
}

impl Serialize for JsonType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        match self {
            Self::String => serializer.serialize_str("string"),
            Self::Number => serializer.serialize_str("number"),
        }
    }
}

pub struct FunctionToolSpecificationParameter {
    pub name: String,
    pub required: bool,
    pub r#type: JsonType,
    pub description: String,
}

impl Serialize for FunctionToolSpecificationParameter {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("type", &self.r#type)?;
        map.serialize_entry("description", &self.description)?;
        map.end()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_serialize_tool_spec() {
        let tool_spec = ToolSpecification::Function {
            name: "read_file".to_string(),
            description: "Read a file or whatever".to_string(),
            parameters: FunctionToolSpecificationParameters {
                params: vec![FunctionToolSpecificationParameter {
                    name: "file_path".to_string(),
                    r#type: JsonType::String,
                    required: true,
                    description: "The file path to read from".to_string(),
                }, FunctionToolSpecificationParameter {
                    name: "open_mode".to_string(),
                    r#type: JsonType::String,
                    required: false,
                    description: "The open mode of the file".to_string(),
                }],
            },
        };

        println!("{}", json!(tool_spec));
    }
}
