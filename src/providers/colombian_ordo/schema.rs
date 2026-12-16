use serde::{Deserialize, Deserializer, de};
use serde_json::{Number, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SchemaError {
    #[error("CEC response indicated success=false")]
    UnsuccessfulResponse,
    #[error("CEC response contained no days")]
    EmptyData,
}

#[derive(Debug, Clone)]
pub enum NullableText {
    Text(String),
    Number(Number),
    Null,
}

impl<'de> Deserialize<'de> for NullableText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value {
            Value::Null => Ok(Self::Null),
            Value::String(text) => Ok(Self::Text(text)),
            Value::Number(num) => Ok(Self::Number(num)),
            other => Err(de::Error::custom(format!(
                "expected string, number, or null; got {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CecDayDto {
    pub fecha: String,
    #[serde(default)]
    pub tiempo_liturgico: Option<NullableText>,
    #[serde(default)]
    pub celebracion: Option<NullableText>,
    #[serde(default)]
    pub nombre_celebracion: Option<NullableText>,
    #[serde(default)]
    pub colores_dia: Option<NullableText>,
    #[serde(default)]
    pub color_1: Option<NullableText>,
    #[serde(default)]
    pub color_2: Option<NullableText>,
    #[serde(default)]
    pub color_3: Option<NullableText>,
    #[serde(default)]
    pub oficio: Option<NullableText>,
    #[serde(default)]
    pub misa: Option<NullableText>,
    #[serde(default)]
    pub celebracion_santo: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "RawCecResponseDto")]
pub struct CecResponseDto {
    pub data: Vec<CecDayDto>,
}

#[derive(Deserialize)]
struct RawCecResponseDto {
    success: bool,
    data: Vec<CecDayDto>,
}

impl TryFrom<RawCecResponseDto> for CecResponseDto {
    type Error = SchemaError;

    fn try_from(raw: RawCecResponseDto) -> Result<Self, Self::Error> {
        if !raw.success {
            return Err(SchemaError::UnsuccessfulResponse);
        }
        if raw.data.is_empty() {
            return Err(SchemaError::EmptyData);
        }
        Ok(Self { data: raw.data })
    }
}
