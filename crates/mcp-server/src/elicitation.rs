use std::collections::BTreeMap;

use rmcp::model::{
    BooleanSchema, ConstTitle, ElicitRequest, ElicitRequestParams, ElicitResult, ElicitationAction,
    ElicitationSchema, EnumSchema, InputRequest, PrimitiveSchemaDefinition, SingleSelectEnumSchema,
    StringSchema, TitledSingleSelectEnumSchema,
};
use serde_json::Value;

use crate::form_window::Reply;
use crate::questions::{Form, Kind, Question};

const ACCOUNT_DIGITS: u32 = 4;

impl Form {
    pub(crate) fn into_parameters(self) -> ElicitRequestParams {
        let named = |question: &Question| question.name.clone();
        let required = self
            .questions
            .iter()
            .filter(|question| question.is_required);
        let required: Vec<String> = required.map(named).collect();
        let order: Vec<String> = self.questions.iter().map(named).collect();
        let properties: BTreeMap<String, PrimitiveSchemaDefinition> = self
            .questions
            .into_iter()
            .map(|question| (question.name.clone(), question.into_schema()))
            .collect();
        let mut schema = ElicitationSchema::new(properties);
        schema.property_order = Some(order);
        schema.required = (!required.is_empty()).then_some(required);
        ElicitRequestParams::FormElicitationParams {
            meta: None,
            message: self.message,
            requested_schema: schema,
        }
    }

    pub(crate) fn into_input_request(self) -> InputRequest {
        InputRequest::Elicitation(ElicitRequest::new(self.into_parameters()))
    }
}

impl Question {
    fn into_schema(self) -> PrimitiveSchemaDefinition {
        let suggested = (!self.suggested.is_empty()).then_some(self.suggested);
        let hint = (!self.hint.is_empty()).then_some(self.hint);
        let text = match self.kind {
            Kind::Yes => {
                let schema = BooleanSchema::new()
                    .title(self.label)
                    .with_default(suggested.is_some_and(|answer| answer == true.to_string()));
                let schema = match hint {
                    Some(hint) => schema.description(hint),
                    None => schema,
                };
                return PrimitiveSchemaDefinition::Boolean(schema);
            }
            Kind::Choice(choices) => {
                let choices = choices
                    .into_iter()
                    .map(|choice| ConstTitle::new(choice.value, choice.meaning));
                let mut schema = TitledSingleSelectEnumSchema::new(choices.collect());
                schema.title = Some(self.label.into());
                schema.description = hint.map(Into::into);
                schema.default = suggested;
                let schema = EnumSchema::Single(SingleSelectEnumSchema::Titled(schema));
                return PrimitiveSchemaDefinition::Enum(schema);
            }
            Kind::Digits => StringSchema::new().length(ACCOUNT_DIGITS, ACCOUNT_DIGITS),
            Kind::Day => StringSchema::date(),
            Kind::Text => StringSchema::new(),
        };
        let text = text.title(self.label);
        let text = match hint {
            Some(hint) => text.description(hint),
            None => text,
        };
        PrimitiveSchemaDefinition::String(match suggested {
            Some(suggested) => text.with_default(suggested),
            None => text,
        })
    }
}

impl From<ElicitResult> for Reply {
    fn from(result: ElicitResult) -> Self {
        match result.action {
            ElicitationAction::Accept => {
                Self::Answered(result.content.unwrap_or(Value::Null).into())
            }
            ElicitationAction::Decline => Self::Skipped,
            _ => Self::Stopped,
        }
    }
}
